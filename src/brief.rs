use super::*;
use std::fmt::Write;

impl Run {
    pub(super) fn prefix(&self, through: Option<&str>) -> Result<&[Record]> {
        match through {
            None => Ok(&self.records),
            Some("") => Ok(&[]),
            Some(id) => {
                let i = self
                    .records
                    .iter()
                    .position(|r| r.id == id)
                    .ok_or_else(|| format!("找不到已执行的事件「{id}」"))?;
                Ok(&self.records[..=i])
            }
        }
    }
}

impl Book {
    pub(super) fn snapshot(&self, history: &[Record]) -> BTreeMap<Key, Value> {
        let mut state = self.initial.clone();
        for record in history {
            for change in &record.changes {
                state.insert(change.key.clone(), change.after.clone());
            }
        }
        state
    }
    pub(super) fn check_view(&self, view: &str, state: &BTreeMap<Key, Value>) -> Result<()> {
        self.person(view)?;
        match state[&Key::Person(view.into())] {
            Value::Absent => return Err(format!("{view} 尚未登场")),
            Value::Gone | Value::Dead => return Err(format!("{view} 已退场或离世")),
            _ => (),
        }
        Ok(())
    }
    /// 角色用事件截点，读者用叙述序号。读者只接收作者明确给出的段落与证据。
    pub fn brief(
        &self,
        run: &Run,
        through: Option<&str>,
        view: &str,
        read_to: Option<Tick>,
    ) -> Result<String> {
        if view == "读者" && through.is_some() {
            return Err("读者资料请使用叙述序号，不按事发时刻截断".into());
        }
        if view != "读者" && read_to.is_some() {
            return Err("叙述序号只用于读者资料".into());
        }
        if through.is_none() && !run.ok() {
            return Err(if view == "作者" {
                run.issues.join("\n")
            } else {
                "当前作品未通过校验，请先核对作者资料或指定有效的事件截点".into()
            });
        }
        let mut out = format!("# 《{}》 · {view}视角\n\n", self.name);
        if view == "读者" {
            write_reader(&mut out, run, read_to);
            return Ok(out);
        }
        let history = run.prefix(through)?;
        let state = self.snapshot(history);
        let now = history.last().map_or(0, |r| r.time);
        if view == "作者" {
            write_author(&mut out, history, &state);
        } else {
            self.check_view(view, &state)?;
            let _ = writeln!(
                out,
                "当前时刻 {now}。只用下列个人记录写这位角色的所见所想。传闻、猜测和被排除的说法要分别处理。未经证实的消息不能替代亲历。\n"
            );
            for (k, v) in &state {
                if personal(k, v, view) && v != &Value::Forgotten && introduced(k, &state) {
                    let _ = writeln!(out, "- {k}　{v}");
                }
            }
            write_memory(&mut out, history, view, &state);
        }
        let _ = writeln!(
            out,
            "\n## 下一幕交稿格式\n\n给出正文和一个标记为「世界」的代码块。保持已有姓名与字段拼写，新增独立事件编号。以下是格式示意，方括号内换成稿件内容。未提供的信息先列为待核，不要自行确定。\n"
        );
        let _ = writeln!(
            out,
            "\x60\x60\x60世界\n事件 {} [新编号] [发生了什么]\n参与 [人物]\n\x60\x60\x60",
            now.saturating_add(1)
        );
        out.push_str("\n按实际情节补上前提和变化。涉及知情时写「当 知情 人 事项」，需要人物视角的叙述时可写「叙述 顺序 人 可读段落」「引用 已知事项」。一件事中同一字段只改一次。\n");
        Ok(out)
    }
}

pub(super) fn introduced(k: &Key, state: &BTreeMap<Key, Value>) -> bool {
    let visible = |a: &String| state.get(&Key::Person(a.clone())) != Some(&Value::Absent);
    match k {
        Key::Power(a, _) => visible(a),
        _ => k.owners().all(visible),
    }
}

pub(super) fn personal(k: &Key, v: &Value, view: &str) -> bool {
    match k {
        Key::Person(a)
        | Key::Attribute(a, _)
        | Key::Trait(a, _)
        | Key::Relation(a, _, _)
        | Key::Knowledge(a, _)
        | Key::Belief(a, _)
        | Key::Opinion(a, _)
        | Key::Power(a, _) => a == view,
        Key::Item(_) => matches!(v,Value::Held(holder) if holder==view),
        _ => false,
    }
}

// 只摘取本人做过的决定和本人的叙述。事件标题可能包含幕后事实。
fn write_memory(out: &mut String, history: &[Record], view: &str, state: &BTreeMap<Key, Value>) {
    const LIMIT: usize = 8;
    let recent = history
        .iter()
        .rev()
        .filter(|r| {
            r.actor.as_deref() == Some(view) || r.passage.as_ref().is_some_and(|p| p.pov == view)
        })
        .take(LIMIT)
        .collect::<Vec<_>>();
    if recent.is_empty() {
        return;
    }
    out.push_str("\n## 最近的决定与回忆\n\n");
    for r in recent.into_iter().rev() {
        if r.actor.as_deref() == Some(view)
            && let Some(choice) = &r.choice
        {
            let _ = writeln!(out, "- 时刻 {} · 选择「{choice}」", r.time);
        }
        if let Some(p) = &r.passage
            && p.pov == view
            && !p.reveals.iter().any(|(k, v)| {
                v == &Value::Known
                    && state.get(&Key::Knowledge(view.into(), k.clone())) == Some(&Value::Forgotten)
            })
        {
            let _ = writeln!(out, "- 时刻 {} · {}", r.time, p.text);
        }
    }
}

pub(super) fn pending<'a>(
    history: &[Record],
    scheduled: &'a [Record],
) -> impl Iterator<Item = &'a Delivery> {
    let done: BTreeSet<_> = history.iter().map(|r| r.id.as_str()).collect();
    scheduled
        .iter()
        .flat_map(|r| &r.deliveries)
        .filter(move |d| !done.contains(d.id.as_str()))
}

fn write_author(out: &mut String, history: &[Record], state: &BTreeMap<Key, Value>) {
    if let Some(r) = history.last() {
        let _ = writeln!(
            out,
            "截止时刻 {}，已执行「{}」。资料含幕后真相，人物只能使用自己获得的消息。",
            r.time, r.id
        );
    } else {
        out.push_str("开场前。资料含幕后真相，人物只能使用自己获得的消息。\n");
    }
    out.push_str("\n## 最近发生的事\n\n");
    for r in history.iter().skip(history.len().saturating_sub(6)) {
        let _ = write!(out, "- {} · {} · {}", r.time, r.id, r.text);
        if let Some(name) = &r.choice {
            let _ = write!(out, "　选择「{name}」");
        }
        if r.route.len() > 1 {
            let _ = write!(out, "　当前打算 {}，后续可变", r.route.join(" → "));
        }
        out.push('\n');
    }
    out.push_str("\n## 已安排但尚未到达\n\n");
    let mut count = 0;
    for delivery in pending(history, history) {
        let _ = writeln!(out, "- 时刻 {} · {}", delivery.time, delivery.text);
        count += 1;
    }
    if count == 0 {
        out.push_str("无\n");
    }
    out.push_str("\n## 待回收伏笔\n\n");
    let mut found = false;
    for (k, v) in state {
        if v == &Value::Planted {
            let _ = writeln!(out, "- {k}");
            found = true;
        }
    }
    if !found {
        out.push_str("无\n");
    }
    out.push_str("\n## 当前记录\n\n");
    for (k, v) in state {
        if matches!(k, Key::Thread(_)) || *v == Value::Absent || !introduced(k, state) {
            continue;
        }
        let _ = writeln!(out, "- {k}　{v}");
    }
}

fn write_reader(out: &mut String, run: &Run, until: Option<Tick>) {
    out.push_str("只依据已读段落。角色的转述可能不实，后来查证的结果不应提前写入。\n");
    let mut found = false;
    for p in run.reading_order() {
        if until.is_some_and(|n| p.order > n) {
            break;
        }
        found = true;
        let _ = writeln!(out, "\n## {} · {}\n\n{}\n", p.order, p.pov, p.text);
        for (n, topic) in &p.echoes {
            let _ = writeln!(
                out,
                "- 照应第 {n} 段　{}",
                topic.as_deref().unwrap_or_default()
            );
        }
        for (topic, v) in &p.reveals {
            let _ = writeln!(out, "- {topic}　{v}");
        }
    }
    if !found {
        out.push_str("\n当前还没有读者可见的段落。\n");
    }
}
