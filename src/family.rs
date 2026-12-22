use super::*;
use crate::{rules::Pending, run::Engine};

impl Book {
    // 对开场家谱做拓扑检查，出生事件只允许增加新孩子。
    pub(super) fn check_family(&self) -> Result<()> {
        let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut degree: BTreeMap<&str, usize> = BTreeMap::new();
        for key in self.initial.keys() {
            if let Key::Parent(a, b) = key {
                children.entry(a).or_default().push(b);
                degree.entry(a).or_default();
                *degree.entry(b).or_default() += 1;
            }
        }
        let mut stack = degree
            .iter()
            .filter_map(|(&p, &n)| (n == 0).then_some(p))
            .collect::<Vec<_>>();
        while let Some(p) = stack.pop() {
            if let Some(descendants) = children.get(p) {
                for child in descendants {
                    let n = degree.get_mut(child).expect("已统计所有孩子");
                    *n -= 1;
                    if *n == 0 {
                        stack.push(child);
                    }
                }
            }
        }
        if let Some((p, _)) = degree.into_iter().find(|(_, n)| *n > 0) {
            return Err(format!("亲子关系成环，检查 {p} 的家谱"));
        }
        Ok(())
    }
}

impl Pending {
    pub(super) fn marriage(&mut self, e: &Engine, a: &str, b: &str, join: bool) -> Result<()> {
        self.meet(e, a, b)?;
        let key = Key::marriage(a, b);
        if !join {
            self.check(e, &Condition::Is(key.clone(), Value::Married))?;
        }
        self.put(
            e,
            key,
            if join {
                Value::Married
            } else {
                Value::Separated
            },
        )
    }

    pub(super) fn birth(
        &mut self,
        e: &Engine,
        child: &str,
        place: &str,
        parents: &[String],
    ) -> Result<()> {
        let mut present = false;
        for parent in parents {
            let position = self.read(e, &Key::Person(parent.clone()));
            match position {
                Some(Value::Absent) | None => return Err(format!("家长 {parent} 尚未登场")),
                Some(Value::At(p)) if p == place => {
                    present = true;
                    // 没有地图的作品只登记关系，不据此把家长推定为在场人物。
                    if !p.is_empty() {
                        self.record.people.insert(parent.clone());
                    }
                }
                _ => (),
            }
        }
        if !present {
            return Err(format!("{child} 出生时至少一名登记家长须在场"));
        }
        self.apply(e, &Effect::Enter(child.into(), place.into()))?;
        for parent in parents {
            self.put(e, Key::Parent(parent.clone(), child.into()), Value::Known)?
        }
        Ok(())
    }

    pub(super) fn death(&mut self, e: &Engine, person: &str) -> Result<()> {
        self.location(e, person)?;
        self.put(e, Key::Person(person.into()), Value::Dead)?;
        if self.record.changes.iter().any(|c|matches!(&c.key,Key::Marriage(a,b) if (a==person || b==person) && c.after==Value::Married)){
            return Err("成婚和离世须分为两件事".into())
        }
        for (key, v) in &e.run.state {
            if let Key::Marriage(a, b) = key
                && (a == person || b == person)
                && *v == Value::Married
                && self.read(e, key) == Some(Value::Married)
            {
                self.put(e, key.clone(), Value::Bereaved)?;
            }
        }
        Ok(())
    }

    pub(super) fn inherit(
        &mut self,
        e: &Engine,
        item: &str,
        prior: &str,
        heir: &str,
    ) -> Result<()> {
        self.location(e, heir)?;
        self.check(e, &Condition::Is(Key::Person(prior.into()), Value::Dead))?;
        let item = Key::Item(item.into());
        self.check(e, &Condition::Is(item.clone(), Value::Held(prior.into())))?;
        let kin = Key::Parent(prior.into(), heir.into());
        if self.read(e, &kin) == Some(Value::Known) {
            self.record
                .reasons
                .push(format!("{heir} 是 {prior} 的子女"));
        } else if self.read(e, &Key::marriage(prior, heir)) == Some(Value::Bereaved) {
            self.record
                .reasons
                .push(format!("{heir} 与 {prior} 在离世前是配偶"));
        } else {
            return Err(format!("{heir} 没有从 {prior} 继承的子女或配偶关系"));
        }
        self.put(e, item, Value::Held(heir.into()))
    }

    pub(super) fn teach(
        &mut self,
        e: &Engine,
        teacher: &str,
        student: &str,
        skill: &str,
        amount: i64,
    ) -> Result<()> {
        self.meet(e, teacher, student)?;
        let k = Key::Attribute(student.into(), skill.into());
        let level = self
            .number(e, &k)?
            .checked_add(amount)
            .ok_or("技能值溢出")?;
        self.check(
            e,
            &Condition::Number(
                Key::Attribute(teacher.into(), skill.into()),
                Compare::Ge,
                level,
            ),
        )?;
        self.put(e, k, Value::Number(level))
    }
}
