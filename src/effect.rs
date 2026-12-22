use super::*;
use crate::{rules::Pending, run::Engine};

impl Pending {
    fn tell(&mut self, e: &Engine, a: &str, b: &str, k: &str, delay: Tick) -> Result<()> {
        if a == b {
            return Err("不能给自己传信".into());
        }
        self.active(e, a)?;
        self.check(
            e,
            &Condition::Is(Key::Knowledge(a.into(), k.into()), Value::Known),
        )?;
        let target = Key::Knowledge(b.into(), k.into());
        if delay == 0 {
            self.meet(e, a, b)?;
            self.write(e, &target, &Value::Known)
        } else {
            self.schedule(
                delay,
                format!("{b} 收到 {a} 的消息「{k}」"),
                Effect::Write(target, Value::Known),
            )?;
            Ok(())
        }
    }

    fn set_road(&mut self, e: &Engine, key: &Key, open: bool) -> Result<()> {
        let (duration, _) = self.road_state(e, key)?;
        if let Key::Road(a, b) = key {
            self.record.locations.extend([a.clone(), b.clone()]);
        }
        self.put(e, key.clone(), Value::Road { duration, open })
    }

    pub fn apply(&mut self, e: &Engine, effect: &Effect) -> Result<()> {
        use Effect::*;
        match effect {
            Write(k, v) => self.write(e, k, v),
            Conflict(reason) => Err(format!(
                "{}。依据为{}",
                reason,
                self.record.reasons.join("、")
            )),
            Reject(a, idea) => {
                self.active(e, a)?;
                let k = Key::Belief(a.clone(), idea.clone());
                self.check(e, &Condition::Is(k.clone(), Value::Known))?;
                self.put(e, k, Value::Rejected)
            }
            Add(k, n) => self.add(e, k, *n),
            Verify(a, what) => self.verify(e, a, what),
            Relay(a, b, what, delay) => self.relay(e, a, b, what, *delay),
            Die(a) => self.death(e, a),
            Marry(a, b, join) => self.marriage(e, a, b, *join),
            Birth(a, p, parents) => self.birth(e, a, p, parents),
            Inherit(item, a, b) => self.inherit(e, item, a, b),
            Teach(a, b, skill, n) => self.teach(e, a, b, skill, *n),
            Cast(a, name) => self.cast(e, a, name),
            Market(p, g, share, step) => self.market(e, p, g, *share, *step),
            Trade(a, b, g, n) => self.trade(e, a, b, g, *n),
            Migrate(a, b, n) => self.migrate(e, a, b, *n),
            SetRoad(key, open) => self.set_road(e, key, *open),
            Spread(a, b, tech) => self.spread(e, a, b, tech),
            Pass(item, a, b) => {
                self.meet(e, a, b)?;
                let k = Key::Item(item.clone());
                self.check(e, &Condition::Is(k.clone(), Value::Held(a.clone())))?;
                self.put(e, k, Value::Held(b.clone()))
            }
            Spend(item, a) => {
                self.active(e, a)?;
                let k = Key::Item(item.clone());
                self.check(e, &Condition::Is(k.clone(), Value::Held(a.clone())))?;
                self.put(e, k, Value::Spent)
            }
            Tell(a, b, k, delay) => self.tell(e, a, b, k, *delay),
            Depart(a, to) => {
                let start = self.location(e, a)?;
                let dt = self.route(e, &start, to)?;
                let due =
                    self.schedule(dt, format!("{a} 抵达{to}"), Arrive(a.clone(), to.clone()))?;
                self.put(
                    e,
                    Key::Person(a.clone()),
                    Value::Traveling(start, to.clone(), due),
                )
            }
            Arrive(a, to) => {
                if !matches!(self.active(e,a)?,Value::Traveling(_,dest,t) if &dest==to && t==self.record.time)
                {
                    return Err(format!("{a} 没有匹配的行程"));
                }
                self.record.locations.insert(to.clone());
                self.put(e, Key::Person(a.clone()), Value::At(to.clone()))
            }
            Enter(a, p) => {
                let key = Key::Person(a.clone());
                if self.read(e, &key) != Some(Value::Absent) {
                    return Err(format!("{a} 并非待登场人物"));
                }
                self.record.people.insert(a.clone());
                if !p.is_empty() {
                    self.record.locations.insert(p.clone());
                }
                self.put(e, key, Value::At(p.clone()))
            }
            Leave(a) => {
                self.location(e, a)?;
                self.put(e, Key::Person(a.clone()), Value::Gone)
            }
        }
    }
}
