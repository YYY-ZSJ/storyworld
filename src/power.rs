use super::*;
use crate::{
    rules::Pending,
    run::Engine,
    syntax::{amount, instruction, metric, number},
};

#[derive(Debug)]
pub(super) struct Power {
    cooldown: Tick,
    costs: Vec<(Key, i64)>,
    body: Block,
}

type UserPower = (String, String);

impl Book {
    pub(super) fn start_power(&mut self, w: &[&str]) -> Result<Vec<UserPower>> {
        let ["能力", name, gap, people @ ..] = w else {
            return Err("能力后需要名称、冷却时间和适用人物".into());
        };
        if people.is_empty() || !self.entries.is_empty() {
            return Err("能力须在首个事件之前定义，并列出适用人物".into());
        }
        let cooldown = number(gap)?;
        let mut keys = Vec::new();
        for person in people {
            let key = (person.to_string(), name.to_string());
            if self
                .powers
                .insert(
                    key.clone(),
                    Power {
                        cooldown,
                        costs: vec![],
                        body: Block::default(),
                    },
                )
                .is_some()
            {
                return Err(format!("重复的能力 {person} {name}"));
            }
            keys.push(key);
        }
        Ok(keys)
    }

    pub(super) fn power_line(&mut self, keys: &[UserPower], w: &[&str]) -> Result<()> {
        for key in keys {
            let power = self.powers.get_mut(key).expect("定义中的能力");
            let args: Vec<_> = w
                .iter()
                .map(|&s| if s == "本人" { &key.0[..] } else { s })
                .collect();
            match &args[..] {
                ["消耗", fields @ .., n] => {
                    let k = metric(fields)?;
                    match &k {
                        Key::Resource(_) => (),
                        Key::Attribute(a, _) if a == &key.0 => (),
                        _ => return Err("消耗须使用资源或施展者本人的属性".into()),
                    }
                    if power.costs.iter().any(|(other, _)| other == &k) {
                        return Err(format!("重复的能力消耗 {k}"));
                    }
                    power.costs.push((k, amount(n)?));
                }
                ["当" | "在" | "改变" | "设置", ..] => instruction(&mut power.body, &args)?,
                _ => return Err("能力中可写当、在、消耗、改变、设置，最后写结束".into()),
            }
        }
        Ok(())
    }

    pub(super) fn check_powers(&self, ids: &BTreeMap<String, usize>) -> Result<()> {
        for ((a, name), power) in &self.powers {
            self.person(a)?;
            if power.costs.is_empty() && power.cooldown == 0 {
                return Err(format!("{name} 至少须有消耗或冷却时间"));
            }
            for (key, _) in &power.costs {
                self.key(key)?
            }
            for c in &power.body.conditions {
                self.validate_condition(c, Some(a), true, "", ids)?;
            }
            for effect in &power.body.effects {
                let k = match effect {
                    Effect::Add(k, _) | Effect::Write(k, _) => k,
                    _ => return Err(format!("无效能力效果 {name}")),
                };
                if matches!(k,Key::Attribute(who,_)|Key::Trait(who,_)|Key::Relation(who,_,_) if who!=a)
                {
                    return Err(format!(
                        "能力 {name} 不能直接改写他人属性或内心，请用反应处理"
                    ));
                }
                if power.costs.iter().any(|(cost, _)| cost == k) {
                    return Err(format!("{name} 的消耗与效果重复写入 {k}"));
                }
                self.key(k)?;
            }
        }
        Ok(())
    }
}

impl Pending {
    pub(super) fn cast(&mut self, e: &Engine, who: &str, name: &str) -> Result<()> {
        self.active(e, who)?;
        let k = Key::Power(who.into(), name.into());
        let Some(Value::Ready(t)) = self.read(e, &k) else {
            return Err(format!("{who} 尚未掌握 {name}"));
        };
        if self.record.time < t {
            return Err(format!("{name} 尚在冷却，时刻 {t} 才能再次使用"));
        }
        let power = &e.book.powers[&(who.into(), name.into())];
        for condition in &power.body.conditions {
            self.check(e, condition)?;
        }
        for (resource, cost) in &power.costs {
            self.check(e, &Condition::Number(resource.clone(), Compare::Ge, *cost))?;
            self.add(e, resource, -cost)?;
        }
        for effect in &power.body.effects {
            self.apply(e, effect)?;
        }
        if power.cooldown > 0 {
            let due = self
                .record
                .time
                .checked_add(power.cooldown)
                .ok_or("冷却时间溢出")?;
            self.put(e, k, Value::Ready(due))?;
        }
        self.record
            .reasons
            .push(format!("{who} 施展 {name}，冷却 {} 格", power.cooldown));
        Ok(())
    }
}
