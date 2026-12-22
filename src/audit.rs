use super::*;

pub struct Audit {
    book: Book,
    original: Run,
    index: BTreeMap<String, usize>,
}

pub struct Impact {
    pub category: &'static str,
    pub detail: String,
}

impl Audit {
    pub fn new(book: Book) -> Result<Self> {
        let original = book.run(&Options::default());
        if !original.ok() {
            return Err(original.issues.join("　"));
        }
        let index = original
            .records
            .iter()
            .enumerate()
            .map(|(i, r)| (r.id.clone(), i))
            .collect();
        Ok(Self {
            book,
            original,
            index,
        })
    }

    pub fn definitions(&self) -> impl Iterator<Item = &str> {
        self.book.entries.iter().map(|e| e.id.as_str())
    }

    pub fn check(&self, id: &str) -> Impact {
        let run = self.book.run(&Options {
            omit: BTreeSet::from([id.to_string()]),
            until: None,
        });
        if let Some(reason) = run.issues.first() {
            return Impact {
                category: "发生冲突",
                detail: reason.clone(),
            };
        }
        if let Some(detail) = self.following(&run, id) {
            return Impact {
                category: "后续改变",
                detail,
            };
        }
        let base = &self.original.state;
        let keys: BTreeSet<_> = base.keys().chain(run.state.keys()).collect();
        let changed: Vec<_> = keys
            .into_iter()
            .filter(|k| base.get(*k) != run.state.get(*k))
            .collect();
        // 被后文覆盖的值仍可能改变经过。只看两次演算中都发生的记录。
        if let Some(now) = run.records.iter().find(|now| {
            let old = &self.original.records[self.index[&now.id]];
            old.changes != now.changes
                || old.parents != now.parents
                || old.relations != now.relations
                || old.reasons != now.reasons
        }) {
            let end = if changed.is_empty() {
                "终态一致".into()
            } else {
                format!("终态另有 {} 项不同", changed.len())
            };
            return Impact {
                category: "过程改变",
                detail: format!("{} · 中间状态或判断依据改变，{end}", now.id),
            };
        }
        if let Some(k) = changed.first() {
            let describe =
                |v: Option<&Value>| v.map(ToString::to_string).unwrap_or_else(|| "无".into());
            let mut detail = format!(
                "{k}　{} → {}",
                describe(base.get(*k)),
                describe(run.state.get(*k))
            );
            if changed.len() > 1 {
                detail.push_str(&format!(" 等 {} 项", changed.len()))
            }
            return Impact {
                category: "仅终态改变",
                detail,
            };
        }
        let detail = if let Some(&i) = self.index.get(id) {
            let r = &self.original.records[i];
            if r.passage.is_some() {
                "被删记录含叙述，其他已比较项一致"
            } else if r.changes.is_empty() && r.deliveries.is_empty() {
                "本笔未写入状态，可能是前提核对或独立事实"
            } else {
                "其他事件、时刻、选择和终态一致"
            }
        } else {
            "原稿未触发此项"
        };
        Impact {
            category: "未见影响",
            detail: detail.into(),
        }
    }

    fn following(&self, run: &Run, id: &str) -> Option<String> {
        let mut present = BTreeSet::new();
        for r in &run.records {
            present.insert(&r.id);
            let Some(&i) = self.index.get(&r.id) else {
                return Some(format!("新增 {} · {}", r.id, r.text));
            };
            let old = &self.original.records[i];
            if old.choice != r.choice {
                return Some(format!(
                    "{}　{} → {}",
                    r.actor.as_deref().unwrap_or(""),
                    old.choice.as_deref().unwrap_or("未选"),
                    r.choice.as_deref().unwrap_or("未选")
                ));
            }
            if old.time != r.time {
                return Some(format!("{} · 时刻 {} → {}", r.id, old.time, r.time));
            }
            if old.route != r.route {
                return Some(format!("{} · 接下来的打算改变", r.id));
            }
            if old.passage != r.passage {
                return Some(format!("{} · 读者获得的线索改变", r.id));
            }
        }
        let cycle = format!("@周期/{id}/");
        let lost = self
            .original
            .records
            .iter()
            .find(|r| r.id != id && !r.id.starts_with(&cycle) && !present.contains(&r.id))?;
        Some(format!("不再发生 {} · {}", lost.id, lost.text))
    }
}
