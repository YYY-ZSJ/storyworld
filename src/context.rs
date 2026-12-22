use super::*;
use crate::brief::{introduced, pending, personal};

/// 写作资料的长度按 Unicode 字符计，不假定调用者使用某一种分词器。
#[derive(Default)]
pub struct Context<'a> {
    pub at: Option<&'a str>,
    pub view: Option<&'a str>,
    pub since: Option<&'a str>,
    pub read_to: Option<Tick>,
    pub focus: Vec<&'a str>,
    pub limit: Option<usize>,
}

impl<'a> Context<'a> {
    pub fn parse(mut args: impl Iterator<Item = &'a str>) -> Result<Self> {
        let mut query = Self::default();
        while let Some(flag) = args.next() {
            let value = args.next().ok_or_else(|| format!("{flag} 缺少参数"))?;
            let point = if value == "@开场" { "" } else { value };
            match flag {
                "--at" => query.at = Some(point),
                "--since" => query.since = Some(point),
                "--view" => query.view = Some(value),
                "--read-to" => query.read_to = Some(syntax::number(value)?),
                "--focus" => query.focus.push(value),
                "--limit" => query.limit = Some(syntax::number(value)?),
                _ => return Err(format!("未知的写作参数 {flag}")),
            }
        }
        Ok(query)
    }

    // 保留完整事实。换行、删节提示也计入限制。
    fn render(&self, header: String, mut rows: Vec<String>) -> Result<String> {
        let limit = self.limit.unwrap_or(360);
        if limit < 32 {
            return Err("写作资料至少留 32 字".into());
        }
        if !self.focus.is_empty() {
            rows.retain(|s| self.focus.iter().any(|f| s.contains(f)))
        }
        let mut output = header;
        let mut left = limit
            .checked_sub(output.chars().count())
            .ok_or("标题超过字数上限")?;
        let reserve = format!("\n…省略{}项", rows.len()).chars().count();
        let mut skipped = 0;
        let mut lines = rows.into_iter();
        while let Some(line) = lines.next() {
            let len = line.chars().count() + 1;
            let needed = if skipped == 0 && lines.len() == 0 {
                len
            } else {
                len + reserve
            };
            if needed > left {
                skipped += 1;
                continue;
            }
            output.push('\n');
            output.push_str(&line);
            left -= len;
        }
        if skipped > 0 {
            if reserve > left {
                return Err("字数上限太小，请留出删节提示".into());
            }
            output.push_str(&format!("\n…省略{skipped}项"))
        }
        Ok(output)
    }

    fn reader(&self, run: &Run) -> Result<String> {
        if self.at.is_some() {
            return Err("读者用 --read-to 叙述序号".into());
        }
        let start = match self.since {
            Some("") | None => 0,
            Some(n) => syntax::number(n)?,
        };
        let end = self.read_to.unwrap_or(Tick::MAX);
        if start > end {
            return Err("起点晚于阅读进度".into());
        }
        let mut rows = Vec::new();
        let mut last = 0;
        for p in run
            .reading_order()
            .into_iter()
            .rev()
            .filter(|p| p.order <= end && p.order > start)
        {
            last = last.max(p.order);
            rows.push(format!("{} {} {}", p.order, p.pov, p.text));
            for (k, v) in &p.reveals {
                rows.push(format!("{} {k}={v}", p.order))
            }
        }
        self.render(format!("读者@{}", last.max(start)), rows)
    }
}

impl Book {
    pub fn context(&self, run: &Run, q: &Context) -> Result<String> {
        let view = q.view.unwrap_or("作者");
        let author = view == "作者";
        if q.at.is_none() && !run.ok() {
            return Err(if author {
                run.issues[0].clone()
            } else {
                "请指定一个有效截点".into()
            });
        }
        if view == "读者" {
            return q.reader(run);
        }
        if q.read_to.is_some() {
            return Err("叙述序号只用于读者".into());
        }
        let history = run.prefix(q.at)?;
        let start = if q.since.is_some() {
            run.prefix(q.since)?.len()
        } else {
            0
        };
        let changes = history
            .get(start..)
            .ok_or("增量起点晚于截点。倒叙请重新取本幕资料")?;
        let state = self.snapshot(history);
        if !author {
            self.check_view(view, &state)?
        }
        let time = history.last().map_or(0, |r| r.time);
        let delta = q.since.is_some();
        let mut rows = Vec::new();
        if author {
            if let Some(r) = changes.last() {
                rows.push(format!("{} {}", r.id, r.text));
                if !r.locations.is_empty() || !r.people.is_empty() {
                    let site = r
                        .locations
                        .iter()
                        .chain(&r.people)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" ");
                    rows.push(format!("现场 {site}"));
                }
                if let Some(p) = &r.passage
                    && p.text != r.text
                {
                    rows.push(format!("{}视角 {}", p.pov, p.text))
                }
            }
            rows.extend(pending(history, changes).map(|d| format!("待到@{} {}", d.time, d.text)));
            if delta {
                rows.extend(
                    changes
                        .iter()
                        .filter(|r| r.kind == "到期")
                        .map(|r| format!("已到@{} {}", r.time, r.text)),
                );
            }
        }
        let previous = q.since.map(|_| self.snapshot(&history[..start]));
        rows.extend(self.fields(changes, &state, view, previous.as_ref()));
        q.render(
            format!("{view}@{time}{}", if delta { " 增量" } else { "" }),
            rows,
        )
    }

    fn fields(
        &self,
        changes: &[Record],
        state: &BTreeMap<Key, Value>,
        view: &str,
        previous: Option<&BTreeMap<Key, Value>>,
    ) -> Vec<String> {
        let author = view == "作者";
        let mut seen = BTreeSet::new();
        let mut threads = Vec::new();
        let mut rows = Vec::new();
        for r in changes.iter().rev() {
            if let Some(choice) = &r.choice
                && (author || r.actor.as_deref() == Some(view))
            {
                let plan = if r.route.len() < 2 {
                    choice.clone()
                } else {
                    format!("拟 {}", r.route.join("→"))
                };
                rows.push(format!(
                    "{}@{} {plan}",
                    r.actor.as_deref().unwrap_or_default(),
                    r.time
                ));
            }
            for c in &r.changes {
                if !seen.insert(&c.key) {
                    continue;
                }
                let before = previous.and_then(|s| s.get(&c.key));
                if before == Some(&c.after) {
                    continue;
                }
                if let Some(row) = field(state, &c.key, view) {
                    if author && c.after == Value::Planted {
                        threads.push(format!("{row} ←{}", r.id))
                    } else if author {
                        rows.push(format!("{row} ←{}", r.id))
                    } else {
                        rows.push(row)
                    }
                } else if author && c.after == Value::Forgotten && previous.is_some() {
                    rows.push(format!("{}=已忘记 ←{}", c.key, r.id))
                } else if !author && before.is_some_and(|v| personal(&c.key, v, view)) {
                    if let Key::Item(item) = &c.key {
                        rows.push(format!("不再持有 {item}"))
                    } else if c.after == Value::Forgotten {
                        rows.push("记忆已失效，请刷新人物资料".into())
                    }
                }
            }
        }
        // 出生前预设的属性在首次出场时才成为可见事实。
        for k in self.initial.keys() {
            if previous.is_none_or(|s| !introduced(k, s))
                && !seen.contains(k)
                && let Some(s) = field(state, k, view)
            {
                rows.push(s)
            }
        }
        threads.extend(rows);
        threads
    }
}

fn field(state: &BTreeMap<Key, Value>, k: &Key, view: &str) -> Option<String> {
    let v = state.get(k)?;
    if !introduced(k, state) || matches!(v, Value::Absent | Value::Forgotten) {
        return None;
    }
    if view != "作者" && !personal(k, v, view) {
        return None;
    }
    if matches!(v,Value::At(p) if p.is_empty()) {
        return None;
    }
    let name = k.to_string();
    Some(if v == &Value::Known {
        name
    } else {
        format!("{name}={v}")
    })
}
