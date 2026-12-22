use super::*;
use crate::{rules::Pending, run::Engine};

impl Pending {
    pub fn check(&mut self, engine: &Engine, condition: &Condition) -> Result<()> {
        use Condition::*;
        let reason = match condition {
            After(id, dt) => {
                let source = engine.past(id)?;
                let due = source.time.checked_add(*dt).ok_or("时间溢出")?;
                if self.record.time < due {
                    return Err(format!("需等到 {due}，前因 {id}"));
                }
                self.record.parents.insert(id.clone());
                if *dt == 0 {
                    format!("需要 {id}")
                } else {
                    format!("{id} 后已过 {dt} 个时间单位")
                }
            }
            Choice(id, option) => {
                let source = engine.past(id)?;
                self.record.parents.insert(id.clone());
                let actual = source.choice.as_deref().unwrap_or("未决定");
                if actual != option {
                    return Err(format!("{id} 选了「{actual}」，当前需要「{option}」"));
                }
                format!("{id} 选择 {actual}")
            }
            Present(place, people) => {
                for a in people {
                    let here = self.location(engine, a)?;
                    if place != &here {
                        return Err(format!("{a} 在{here}，无法出现在{place}"));
                    }
                }
                format!("{} 在{place}", people.join("、"))
            }
            Together(people) => {
                for a in &people[1..] {
                    self.meet(engine, &people[0], a)?
                }
                format!("{} 在同一地点", people.join("、"))
            }
            Active(people) => {
                for a in people {
                    self.active(engine, a)?;
                }
                format!("{} 可以参与", people.join("、"))
            }
            Believes(person, topic, want) => {
                let k = Key::Opinion(person.clone(), topic.clone());
                let actual = self
                    .read(engine, &k)
                    .ok_or_else(|| format!("{person} 对「{topic}」还没有说法"))?;
                if actual.account() != Some(want.as_str()) {
                    return Err(format!("{k} 为「{actual}」，需要「{want}」"));
                }
                format!("{k} 为 {actual}")
            }
            RoadOpen(k, want) => {
                let (_, open) = self.road_state(engine, k)?;
                let status = if open { "通行" } else { "封闭" };
                if open != *want {
                    return Err(format!("{k} 当前{status}"));
                }
                format!("{k} {status}")
            }
            Is(k, want) => {
                let actual = self.read(engine, k).ok_or_else(|| format!("缺少「{k}」"))?;
                if &actual != want {
                    return Err(format!("{k} 为「{actual}」，需要「{want}」"));
                }
                format!("{k} 为 {want}")
            }
            Number(k, op, n) => {
                let x = self.number(engine, k)?;
                let n = *n;
                let (passed, sign) = match op {
                    Compare::Eq => (x == n, "="),
                    Compare::Ne => (x != n, "!="),
                    Compare::Ge => (x >= n, ">="),
                    Compare::Gt => (x > n, ">"),
                    Compare::Le => (x <= n, "<="),
                    Compare::Lt => (x < n, "<"),
                };
                if !passed {
                    return Err(format!("{k} 当前 {x}，要求 {sign} {n}"));
                }
                format!("{k} 当前 {x}，满足 {sign} {n}")
            }
        };
        if !self.record.reasons.contains(&reason) {
            self.record.reasons.push(reason);
        }
        Ok(())
    }
}
