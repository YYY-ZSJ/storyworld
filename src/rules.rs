use super::*;
use crate::run::Engine;

pub(super) struct Pending {
    pub record: Record,
    pub timers: Vec<Event>,
}

impl Pending {
    pub fn new(event: &Event, time: Tick, kind: &'static str) -> Self {
        Self {
            record: Record {
                time,
                kind,
                people: BTreeSet::new(),
                locations: event.setting.clone(),
                id: event.id.clone(),
                text: event.text.clone(),
                actor: event.actor.clone(),
                choice: None,
                route: vec![],
                deliveries: vec![],
                passage: None,
                parents: BTreeSet::new(),
                relations: BTreeMap::new(),
                reasons: vec![],
                changes: vec![],
            },
            timers: vec![],
        }
    }

    pub(super) fn read(&mut self, engine: &Engine, key: &Key) -> Option<Value> {
        if let Some(c) = self.record.changes.iter().find(|c| &c.key == key) {
            return Some(c.after.clone());
        }
        if let Some(id) = engine.source.get(key) {
            self.record.parents.insert(id.clone());
            if self.record.relation(id) == Relation::Overwrite {
                self.record.relations.remove(id);
            }
        }
        engine.run.state.get(key).cloned()
    }

    pub(super) fn active(&mut self, engine: &Engine, a: &str) -> Result<Value> {
        self.record.people.insert(a.to_owned());
        match self.read(engine, &Key::Person(a.into())) {
            Some(Value::Absent) => Err(format!("{a} 未登场")),
            Some(Value::At(p)) if !p.is_empty() => {
                self.record.locations.insert(p.clone());
                Ok(Value::At(p))
            }
            None => Err(format!("未登记人物 {a}")),
            Some(Value::Dead) => Err(format!("{a} 已离世")),
            Some(Value::Gone) => Err(format!("{a} 已退场")),
            Some(v) => Ok(v),
        }
    }

    pub(super) fn location(&mut self, engine: &Engine, a: &str) -> Result<String> {
        match self.active(engine, a)? {
            Value::At(p) => Ok(p),
            v => Err(format!("{a} 还在途中，{v}")),
        }
    }

    pub(super) fn meet(&mut self, engine: &Engine, a: &str, b: &str) -> Result<()> {
        if a == b {
            return Err("需要两名不同人物".into());
        }
        let x = self.location(engine, a)?;
        let y = self.location(engine, b)?;
        if x != y {
            return Err(format!("{a} 在{x}，{b} 在{y}，无法当面交接"));
        }
        Ok(())
    }

    pub(super) fn put(&mut self, e: &Engine, k: Key, v: Value) -> Result<()> {
        if self.record.changes.iter().any(|c| c.key == k) {
            return Err(format!("同一事件重复写入 {k}，请拆开"));
        }
        // 单纯替换旧值只用于留下变更历史。递增、条件等已读过的值仍保留读取来源。
        if let Some(id) = e.source.get(&k)
            && self.record.parents.insert(id.clone())
        {
            self.record
                .relations
                .insert(id.clone(), Relation::Overwrite);
        }
        let old = e.run.state.get(&k).cloned();
        if old.as_ref() == Some(&v) {
            return Err(format!("{k} 已经是「{v}」"));
        }
        self.record.changes.push(Change {
            key: k,
            before: old,
            after: v,
        });
        Ok(())
    }

    pub(super) fn schedule(&mut self, dt: Tick, text: String, effect: Effect) -> Result<Tick> {
        let due = self.record.time.checked_add(dt).ok_or("时间溢出")?;
        let id = format!("@{}/{}", self.record.id, self.timers.len() + 1);
        let body = Block {
            conditions: vec![Condition::After(self.record.id.clone(), dt)],
            effects: vec![effect],
            narration: None,
        };
        self.record.deliveries.push(Delivery {
            id: id.clone(),
            time: due,
            text: text.clone(),
        });
        self.timers.push(Event {
            id,
            line: 0,
            text,
            setting: BTreeSet::new(),
            time: Some(due),
            actor: None,
            cycle: None,
            body,
            options: vec![],
            agenda: None,
        });
        Ok(due)
    }

    pub(super) fn write(&mut self, e: &Engine, k: &Key, v: &Value) -> Result<()> {
        match (k, v) {
            (Key::Thread(_), Value::Paid) => {
                self.check(e, &Condition::Is(k.clone(), Value::Planted))?
            }
            (Key::State(_) | Key::Truth(_), _) => (),
            (Key::Knowledge(a, _), Value::Forgotten) => {
                self.active(e, a)?;
                self.check(e, &Condition::Is(k.clone(), Value::Known))?;
            }
            (Key::Knowledge(a, _), Value::Known) => {
                self.active(e, a)?;
                if self.read(e, k) == Some(Value::Known) {
                    return Err(format!("重复登记 {k}"));
                }
            }
            (Key::Opinion(a, _), Value::Reported(_)) => {
                self.active(e, a)?;
                if matches!(self.read(e, k), Some(Value::Witnessed(_))) {
                    return Err(format!("不能用传闻覆盖 {k} 的查证记录"));
                }
            }
            _ => {
                if self.read(e, k).is_some() {
                    return Err(format!("重复登记 {k}"));
                }
                match (k, v) {
                    (Key::Technology(town, _), _) => {
                        self.record.locations.insert(town.clone());
                    }
                    (Key::Power(a, _) | Key::Belief(a, _), _) | (_, Value::Held(a)) => {
                        self.active(e, a)?;
                    }
                    _ => (),
                }
            }
        }
        self.put(e, k.clone(), v.clone())
    }

    pub(super) fn number(&mut self, e: &Engine, k: &Key) -> Result<i64> {
        for person in k.owners() {
            let position = Key::Person(person.clone());
            if e.book.initial.get(&position) == Some(&Value::Absent)
                && self.read(e, &position) == Some(Value::Absent)
            {
                return Err(format!("{person} 未登场，不能使用「{k}」"));
            }
        }
        match self.read(e, k) {
            Some(Value::Number(n)) => Ok(n),
            _ => Err(format!("{k} 未定义")),
        }
    }

    pub(super) fn add(&mut self, e: &Engine, k: &Key, n: i64) -> Result<()> {
        match k {
            Key::Trait(a, _) | Key::Attribute(a, _) | Key::Relation(a, _, _) => {
                self.active(e, a)?;
            }
            Key::Population(p)
            | Key::Funds(p)
            | Key::Price(p, _)
            | Key::Stock(p, _)
            | Key::Influence(p, _) => {
                self.record.locations.insert(p.clone());
            }
            _ => (),
        }
        let value = self.number(e, k)?.checked_add(n).ok_or("数值溢出")?;
        k.check_number(value)?;
        self.put(e, k.clone(), Value::Number(value))
    }
}
