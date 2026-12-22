use super::*;

impl Book {
    pub(super) fn validate_effect(
        &self,
        effect: &Effect,
        event: &Event,
        block: &Block,
    ) -> Result<()> {
        use Effect::*;
        match effect {
            Write(k, v) => {
                self.key(k)?;
                if let Value::Held(a) = v {
                    self.person(a)?;
                }
            }
            Add(k, _) | SetRoad(k, _) => self.key(k)?,
            Pass(_, a, b)
            | Tell(a, b, _, _)
            | Relay(a, b, _, _)
            | Marry(a, b, _)
            | Inherit(_, a, b) => {
                self.person(a)?;
                self.person(b)?;
                if a == b {
                    return Err("需要两名不同人物".into());
                }
            }
            Spend(_, a) | Reject(a, _) | Leave(a) | Die(a) | Verify(a, _) => self.person(a)?,
            Conflict(_) if event.time.is_some() || block.effects.len() != 1 => {
                return Err("冲突只能作为反应的唯一效果".into());
            }
            Conflict(_) => (),
            Enter(a, p) => {
                self.person(a)?;
                self.start_place(p)?;
            }
            Depart(a, p) | Arrive(a, p) => {
                self.person(a)?;
                self.place(p)?;
            }
            Birth(a, p, parents) => {
                self.start_place(p)?;
                self.person(a)?;
                if parents.iter().collect::<BTreeSet<_>>().len() != parents.len() {
                    return Err("家长不能重复".into());
                }
                for parent in parents {
                    self.key(&Key::Parent(parent.clone(), a.clone()))?
                }
            }
            Teach(a, b, k, _) => {
                self.key(&Key::Attribute(a.clone(), k.clone()))?;
                self.key(&Key::Attribute(b.clone(), k.clone()))?;
            }
            Cast(a, p) => self.key(&Key::Power(a.clone(), p.clone()))?,
            Market(p, g, _, _) => self.key(&Key::Stock(p.clone(), g.clone()))?,
            Trade(a, b, g, _) => {
                self.key(&Key::Stock(a.clone(), g.clone()))?;
                self.key(&Key::Stock(b.clone(), g.clone()))?;
            }
            Migrate(a, b, _) => {
                self.key(&Key::Population(a.clone()))?;
                self.key(&Key::Population(b.clone()))?;
            }
            Spread(a, b, _) => {
                self.place(a)?;
                self.place(b)?;
            }
        }
        Ok(())
    }
}
