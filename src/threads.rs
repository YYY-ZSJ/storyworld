use super::*;

/// 只统计回收事件的直接引用。是否必须有这笔前因仍需用试删检验。
#[derive(Debug)]
pub struct ThreadTrace<'a> {
    pub name: &'a str,
    pub setup: &'a Record,
    pub payoff: Option<&'a Record>,
    pub next: Vec<&'a Record>,
}

impl Run {
    pub fn threads(&self) -> Vec<ThreadTrace<'_>> {
        let mut traces = Vec::<ThreadTrace>::new();
        let mut index = BTreeMap::new();
        let mut paid: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for r in &self.records {
            for parent in &r.parents {
                if let Some(ids) = paid.get(parent.as_str()) {
                    for &i in ids {
                        traces[i].next.push(r)
                    }
                }
            }
            for change in &r.changes {
                let Key::Thread(name) = &change.key else {
                    continue;
                };
                if change.after == Value::Planted {
                    index.insert(name.as_str(), traces.len());
                    traces.push(ThreadTrace {
                        name,
                        setup: r,
                        payoff: None,
                        next: vec![],
                    })
                } else if let Some(&i) = index.get(name.as_str()) {
                    traces[i].payoff = Some(r);
                    paid.entry(&r.id).or_default().push(i)
                }
            }
        }
        traces
    }
}

impl ThreadTrace<'_> {
    pub fn consequence(&self) -> String {
        let Some(r) = self.payoff else {
            return "待回收".into();
        };
        let effects = r
            .changes
            .iter()
            .filter(|c| !matches!(c.key, Key::Thread(_)))
            .map(|c| format!("{}　{} → {}", c.key, report::display_before(c), c.after));
        let jobs = r
            .deliveries
            .iter()
            .map(|d| format!("安排时刻 {} · {}", d.time, d.text));
        effects.chain(jobs).collect::<Vec<_>>().join("、")
    }
}
