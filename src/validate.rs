use super::*;

impl Book {
    pub(super) fn person(&self, name: &str) -> Result<()> {
        if !self.initial.contains_key(&Key::Person(name.into())) {
            return Err(format!("未声明人物「{name}」"));
        }
        Ok(())
    }
    pub(super) fn place(&self, name: &str) -> Result<()> {
        if !self.places.contains(name) {
            return Err(format!("未声明地点「{name}」"));
        }
        Ok(())
    }
    fn exists_at_start(&self, a: &str) -> Result<()> {
        self.person(a)?;
        if self.initial[&Key::Person(a.into())] == Value::Absent {
            return Err(format!("{a} 未登场，不能预置这项记录"));
        }
        Ok(())
    }
    pub(super) fn start_place(&self, p: &str) -> Result<()> {
        if p.is_empty() && self.places.is_empty() {
            Ok(())
        } else {
            self.place(p)
        }
    }
    pub(super) fn key(&self, key: &Key) -> Result<()> {
        use Key::*;
        match key {
            Person(a)
            | Trait(a, _)
            | Attribute(a, _)
            | Knowledge(a, _)
            | Belief(a, _)
            | Opinion(a, _) => self.person(a)?,
            Relation(a, b, _) | Parent(a, b) | Marriage(a, b) => {
                self.person(a)?;
                self.person(b)?;
                if a == b && !matches!(key, Relation(..)) {
                    return Err(format!("{key} 需要两个不同人物"));
                }
            }
            Power(a, name) => {
                self.person(a)?;
                if !self.powers.contains_key(&(a.clone(), name.clone())) {
                    return Err(format!("未定义 {a} 可用的能力「{name}」"));
                }
            }
            Road(from, to) => {
                self.place(from)?;
                self.place(to)?;
                if !self.initial.contains_key(key) {
                    return Err(format!("没有从{from}到{to}的路线"));
                }
            }
            Population(p)
            | Funds(p)
            | Stock(p, _)
            | Price(p, _)
            | Shortfall(p, _)
            | Influence(p, _)
            | Technology(p, _) => self.place(p)?,
            _ => (),
        }
        if (key.numeric() || matches!(key, State(_))) && !self.initial.contains_key(key) {
            return Err(format!("未定义「{key}」初值"));
        }
        Ok(())
    }

    pub(super) fn validate(&self, ids: &BTreeMap<String, usize>) -> Result<()> {
        for (k, v) in &self.initial {
            self.key(k)?;
            match (k, v) {
                (_, Value::At(p)) => self.start_place(p)?,
                (_, Value::Held(a))
                | (
                    Key::Opinion(a, _)
                    | Key::Knowledge(a, _)
                    | Key::Belief(a, _)
                    | Key::Power(a, _),
                    _,
                ) => self.exists_at_start(a)?,
                (Key::Parent(a, b) | Key::Marriage(a, b), _) => {
                    self.exists_at_start(a)?;
                    self.exists_at_start(b)?;
                }
                (Key::Stock(p, _), _) => self.key(&Key::Population(p.clone()))?,
                _ => (),
            }
        }
        self.check_family()?;
        self.check_powers(ids)?;
        for id in &self.endings {
            if !ids.contains_key(id) {
                return Err(format!("结局指向未知事件「{id}」"));
            }
        }
        let mut order = BTreeMap::new();
        for event in &self.entries {
            self.validate_event(event, ids)
                .map_err(|why| format!("第 {} 行 · {} · {why}", event.line, event.id))?;
            for scene in std::iter::once(&event.body)
                .chain(event.options.iter().map(|x| &x.body))
                .filter_map(|b| b.narration.as_ref())
            {
                if let Some(prev) = order.insert(scene.order, &event.id)
                    && prev != &event.id
                {
                    return Err(format!(
                        "叙述顺序 {} 重复于 {prev} 和 {}",
                        scene.order, event.id
                    ));
                }
            }
        }
        Ok(())
    }

    fn validate_event(&self, event: &Event, ids: &BTreeMap<String, usize>) -> Result<()> {
        let actor = event.actor.as_deref();
        let automatic = event.agenda.is_some();
        if let Some(a) = actor {
            self.person(a)?;
            if !event.body.effects.is_empty() {
                return Err("抉择或自主行动的效果应写在对应方案内".into());
            }
            if let Some(agenda) = &event.agenda {
                if event.options.is_empty() || agenda.goals.is_empty() {
                    return Err("自主行动至少要有一个目标和一个行动".into());
                }
                if event.options.iter().any(|o| o.body.effects.is_empty()) {
                    return Err("自主行动至少需要一项效果".into());
                }
                for goal in &agenda.goals {
                    self.validate_condition(&goal.condition, actor, true, &event.id, ids)?;
                    for (_, c) in &goal.modifiers {
                        self.validate_condition(c, actor, true, &event.id, ids)?
                    }
                }
            } else {
                if event.options.len() < 2 {
                    return Err("抉择至少需要两个方案".into());
                }
                if event.options[..event.options.len() - 1]
                    .iter()
                    .any(|o| o.body.conditions.is_empty())
                {
                    return Err("无条件方案只能放在最后".into());
                }
            }
        }
        if event.time.is_none() && event.body.conditions.is_empty() {
            return Err("反应缺少触发条件".into());
        }
        for block in std::iter::once(&event.body).chain(event.options.iter().map(|o| &o.body)) {
            if let Some(scene) = &block.narration {
                if event.cycle.is_some() {
                    return Err("请在单次事件上安排叙述顺序".into());
                }
                if scene.pov == "全知" {
                    if !scene.quotes.is_empty() {
                        return Err("全知视角用揭示，引用只用于人物已知事项".into());
                    }
                } else {
                    self.person(&scene.pov)?;
                }
                if event.body.narration.is_some()
                    && event.options.iter().any(|o| o.body.narration.is_some())
                {
                    return Err("同一抉择的共用叙述和方案叙述只能保留一处".into());
                }
            }
            for check in &block.conditions {
                self.validate_condition(check, actor, automatic, &event.id, ids)?;
            }
            for effect in &block.effects {
                if automatic {
                    plan::validate_action(effect, actor.expect("自主行动有主体"))?
                }
                self.validate_effect(effect, event, block)?;
            }
        }
        Ok(())
    }

    pub(super) fn validate_condition(
        &self,
        check: &Condition,
        actor: Option<&str>,
        automatic: bool,
        id: &str,
        ids: &BTreeMap<String, usize>,
    ) -> Result<()> {
        use Condition::*;
        match check {
            After(p, _) | Choice(p, _) => {
                if automatic {
                    return Err(
                        "自主行动要根据本人掌握的信息和公共状态判断，不能读取事件编号".into(),
                    );
                }
                if !ids.contains_key(p) || p == id {
                    return Err(format!("无效前因「{p}」"));
                }
                if let Choice(_, name) = check {
                    let src = &self.entries[ids[p]];
                    if !(src.options.iter().any(|o| o.name == *name)
                        || src.agenda.is_some() && name == "暂缓")
                    {
                        return Err(format!("未知方案「{p} {name}」"));
                    }
                }
            }
            Present(_, people) | Active(people) | Together(people) => {
                if let Present(p, _) = check {
                    self.place(p)?
                }
                for a in people {
                    self.person(a)?;
                    if automatic && actor != Some(a.as_str()) {
                        return Err(format!("自主行动不能远程查看 {a} 的位置"));
                    }
                }
            }
            Believes(person, _, _) => {
                self.person(person)?;
                if actor.is_some_and(|a| a != person) {
                    return Err(format!("不能读取 {person} 的认知"));
                }
            }
            RoadOpen(k, _) => self.key(k)?,
            Is(k, _) | Number(k, _, _) => {
                self.key(k)?;
                if let Is(_, Value::Held(a)) = check {
                    self.person(a)?;
                    if automatic && actor != Some(a.as_str()) {
                        return Err(format!("自主行动不能查看 {a} 的物品"));
                    }
                }
                if let Some(person) = actor {
                    match k {
                        Key::Truth(_) => {
                            return Err(format!("{person} 不能读取作者真相，请先查证或听说"));
                        }
                        Key::Knowledge(a, _)
                        | Key::Belief(a, _)
                        | Key::Opinion(a, _)
                        | Key::Trait(a, _)
                        | Key::Relation(a, _, _)
                            if a != person =>
                        {
                            return Err(format!("{person} 无法直接读取 {a} 的内心"));
                        }
                        Key::Attribute(a, _) if automatic && a != person => {
                            return Err(format!("自主行动不能查看 {a} 的属性"));
                        }
                        Key::Thread(_) if automatic => {
                            return Err("自主行动不能感知作者的伏笔标签".into());
                        }
                        _ => (),
                    }
                }
            }
        }
        Ok(())
    }
}
