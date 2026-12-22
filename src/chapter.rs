use super::*;

#[derive(Debug)]
pub struct Chapter {
    pub source: String,
    pub first_event: String,
    pub summary: String,
}

fn as_markdown(src: &str) -> String {
    if src.lines().any(|s| s.trim() == "```世界") {
        src.trim_end().to_owned()
    } else {
        format!("```世界\n{}\n```", src.trim_end())
    }
}

fn require_event(text: &str) -> Result<()> {
    let fenced = text.lines().any(|s| s.trim().starts_with("```"));
    let mut inside = !fenced;
    for line in text.lines().map(str::trim) {
        if line == "```世界" {
            inside = true;
            continue;
        }
        if line == "```" {
            inside = false;
            continue;
        }
        if !inside || line.is_empty() || line.starts_with('#') {
            continue;
        }
        return match line.split_whitespace().next() {
            Some("事件" | "抉择" | "反应" | "周期" | "自主") => Ok(()),
            _ => Err("新幕第一条规则须是独立事件，不能把效果接在上一幕末尾".into()),
        };
    }
    Err("新幕还没有事件。可提交规则或带「世界」围栏的正文".into())
}

/// 审核新幕只生成候选文本。只有调用者显式接纳才会使用新版本。
pub fn review_chapter(source: &str, fragment: &str, through: Option<&str>) -> Result<Chapter> {
    review(source, fragment, through, false)
}

/// 连载稿允许把新伏笔留到以后，已经兑现的伏笔和声明的结局仍须成立。
pub fn review_serial(source: &str, fragment: &str, through: Option<&str>) -> Result<Chapter> {
    review(source, fragment, through, true)
}

fn review(source: &str, fragment: &str, through: Option<&str>, serial: bool) -> Result<Chapter> {
    let fragment = fragment.trim_start_matches('\u{feff}');
    require_event(fragment)?;
    let base = Book::parse(source)?;
    let original = base.run(&Options::default());
    let history = original.prefix(through)?;
    let merged = if source.contains("```世界") || fragment.contains("```世界") {
        format!("{}\n\n{}\n", as_markdown(source), as_markdown(fragment))
    } else {
        format!("{}\n\n{}\n", source.trim_end(), fragment.trim_end())
    };
    let book = Book::parse(&merged)?;
    let candidate = book.run_with_endings(&Options::default(), !serial);
    if !candidate.ok() {
        return Err(candidate.issues.join("　"));
    }
    if serial {
        for (k, v) in &original.state {
            if *v == Value::Paid && candidate.state.get(k) != Some(&Value::Paid) {
                return Err(format!("连载稿不能撤销已回收的{k}"));
            }
        }
    }
    if !candidate.records.starts_with(history) {
        let first = history
            .iter()
            .zip(&candidate.records)
            .find(|(a, b)| a != b)
            .map(|(a, _)| a.id.as_str())
            .unwrap_or("原稿");
        return Err(format!(
            "新幕改动了选定截点之前的经历，最早差异在「{first}」。请提前截点或调整新幕时刻"
        ));
    }
    let added: BTreeSet<_> = book.entries[base.entries.len()..]
        .iter()
        .map(|e| e.id.as_str())
        .collect();
    let first = candidate
        .records
        .iter()
        .find(|r| {
            added.contains(r.id.as_str())
                || r.id
                    .strip_prefix("@周期/")
                    .and_then(|s| s.split('/').next())
                    .is_some_and(|id| added.contains(id))
        })
        .ok_or("新幕没有发生。请检查反应、周期或自主行动的触发条件")?;
    let summary = describe(&original, &candidate);
    Ok(Chapter {
        first_event: first.id.clone(),
        source: merged,
        summary,
    })
}

fn describe(original: &Run, candidate: &Run) -> String {
    let old: BTreeMap<_, _> = original.records.iter().map(|r| (&r.id, r)).collect();
    let new: BTreeMap<_, _> = candidate.records.iter().map(|r| (&r.id, r)).collect();
    let mut changed = Vec::new();
    for rec in &original.records {
        match new.get(&rec.id) {
            Some(now) if now.choice != rec.choice => changed.push(format!(
                "{} 从「{}」改为「{}」",
                rec.id,
                rec.choice.as_deref().unwrap_or("未选"),
                now.choice.as_deref().unwrap_or("未选")
            )),
            Some(now) if now.route != rec.route => {
                changed.push(format!("{} 的后续打算改变", rec.id))
            }
            Some(now) if now.passage != rec.passage => {
                changed.push(format!("{} 透露给读者的线索改变", rec.id))
            }
            Some(now) if now.time != rec.time => {
                changed.push(format!("{} 从时刻 {} 移到 {}", rec.id, rec.time, now.time))
            }
            None => changed.push(format!("{} 不再发生", rec.id)),
            _ => (),
        }
    }
    let more = new.keys().filter(|id| !old.contains_key(*id)).count();
    let diffs = original
        .state
        .keys()
        .chain(candidate.state.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|k| original.state.get(*k) != candidate.state.get(*k))
        .count();
    let mut summary = format!(
        "校验通过 · 新增 {more} 条执行记录，{} 条原有事件发生变化或取消，{diffs} 项终态不同。",
        changed.len()
    );
    for line in changed.iter().take(6) {
        summary.push_str(&format!("\n{line}"))
    }
    let pending: Vec<_> = candidate
        .state
        .iter()
        .filter(|(_, v)| **v == Value::Planted)
        .map(|(k, _)| k.to_string())
        .collect();
    if !pending.is_empty() {
        summary.push_str(&format!(
            "\n连载待续，合卷前须回收 {}。",
            pending.join("、")
        ));
    }
    summary
}
