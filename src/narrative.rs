use super::*;
use crate::{rules::Pending, run::Engine};

#[derive(Debug, Clone)]
pub(super) struct Narration {
    pub order: Tick,
    pub pov: String,
    pub text: String,
    pub topics: Vec<String>,
    pub quotes: Vec<String>,
    pub echoes: Vec<(Tick, Option<String>)>,
}

// 按叙述顺序排列的段落保留当时的证据，后来的发现不会回填旧场景。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub order: Tick,
    pub pov: String,
    pub text: String,
    pub reveals: Vec<(String, Value)>,
    pub echoes: Vec<(Tick, Option<String>)>,
}

impl Run {
    pub fn reading_order(&self) -> Vec<&Passage> {
        let mut pages: Vec<_> = self
            .records
            .iter()
            .filter_map(|r| r.passage.as_ref())
            .collect();
        pages.sort_by_key(|p| p.order);
        pages
    }

    // 回看只连接阅读次序。倒叙允许后发生的事先呈现，不能倒过来写入世界因果图。
    pub(super) fn check_reading(&self) -> Result<()> {
        let mut seen = BTreeMap::new();
        for page in self.reading_order() {
            for (n, topic) in &page.echoes {
                let prior: &&Passage = seen
                    .get(n)
                    .ok_or_else(|| format!("叙述 {} 照应了读者还没看过的第 {n} 段", page.order))?;
                if let Some(key) = topic
                    && !prior.reveals.iter().any(|(k, _)| k == key)
                {
                    return Err(format!(
                        "叙述 {} 照应「{key}」，但第 {n} 段未向读者揭示此事",
                        page.order
                    ));
                }
            }
            seen.insert(page.order, page);
        }
        Ok(())
    }
}

impl Value {
    pub(super) fn account(&self) -> Option<&str> {
        match self {
            Self::Reported(s) | Self::Witnessed(s) => Some(s),
            _ => None,
        }
    }
}

impl Pending {
    pub(super) fn verify(&mut self, e: &Engine, who: &str, topic: &str) -> Result<()> {
        self.active(e, who)?;
        let Some(Value::Label(truth)) = self.read(e, &Key::Truth(topic.into())) else {
            return Err(format!("无法查证「{topic}」，世界尚未确立此事"));
        };
        self.put(
            e,
            Key::Opinion(who.into(), topic.into()),
            Value::Witnessed(truth),
        )
    }

    pub(super) fn relay(
        &mut self,
        e: &Engine,
        from: &str,
        to: &str,
        topic: &str,
        delay: Tick,
    ) -> Result<()> {
        if from == to {
            return Err("不能向自己转述".into());
        }
        self.active(e, from)?;
        let claim = self.read(e, &Key::Opinion(from.into(), topic.into()));
        let text = claim
            .as_ref()
            .and_then(Value::account)
            .ok_or_else(|| format!("{from} 还没听说或查证「{topic}」"))?;
        let k = Key::Opinion(to.into(), topic.into());
        let v = Value::Reported(text.into());
        if delay == 0 {
            self.meet(e, from, to)?;
            self.write(e, &k, &v)
        } else {
            self.schedule(
                delay,
                format!("{to} 收到 {from} 关于「{topic}」的说法"),
                Effect::Write(k, v),
            )?;
            Ok(())
        }
    }

    pub(super) fn narrate(&mut self, e: &Engine, scene: &Narration) -> Result<()> {
        let who = &scene.pov;
        let omniscient = who == "全知";
        if !omniscient {
            self.active(e, who)?;
        }
        let mut reveals = Vec::new();
        for topic in &scene.topics {
            let key = if omniscient {
                Key::Truth(topic.clone())
            } else {
                Key::Opinion(who.clone(), topic.clone())
            };
            let Some(value) = self.read(e, &key) else {
                return Err(format!("视角越界，{who} 还不能揭示「{topic}」"));
            };
            reveals.push((topic.clone(), value));
        }
        for fact in &scene.quotes {
            if self.read(e, &Key::Knowledge(who.clone(), fact.clone())) != Some(Value::Known) {
                return Err(format!("视角越界，{who} 尚不知道「{fact}」"));
            }
            reveals.push((fact.clone(), Value::Known));
        }
        self.record.passage = Some(Passage {
            order: scene.order,
            pov: who.clone(),
            text: scene.text.clone(),
            reveals,
            echoes: scene.echoes.clone(),
        });
        Ok(())
    }
}
