use super::*;
use std::fmt::Write;

// 协议用制表符分列。所有用户字段均由 split_whitespace 解析，不含制表符或换行。
pub fn report(source: &str, options: &Options) -> String {
    let book = match Book::parse(source) {
        Ok(b) => b,
        Err(e) => return format!("错误\t{e}\n"),
    };
    let run = book.run(options);
    let mut out = format!("世界\t{}\n", book.name);
    for (key, value) in book.initial {
        let _ = writeln!(out, "初始\t{key}\t{value}");
    }
    for e in &book.entries {
        let _ = writeln!(
            out,
            "计划\t{}\t{}\t{}\t{}",
            e.id,
            e.time.map(|t| t.to_string()).unwrap_or_default(),
            e.text,
            e.line
        );
    }
    for r in &run.records {
        let _ = writeln!(
            out,
            "记录\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            r.id,
            r.time,
            r.kind,
            r.text,
            r.actor.as_deref().unwrap_or(""),
            r.choice.as_deref().unwrap_or(""),
            r.parents.iter().cloned().collect::<Vec<_>>().join(" ")
        );
        for parent in &r.parents {
            let _ = writeln!(out, "关联\t{parent}\t{}", r.relation(parent).label());
        }
        let _ = writeln!(
            out,
            "现场\t{}\t{}",
            r.people.iter().cloned().collect::<Vec<_>>().join(" "),
            r.locations.iter().cloned().collect::<Vec<_>>().join(" ")
        );
        if !r.route.is_empty() {
            let _ = writeln!(out, "打算\t{}", r.route.join(" "));
        }
        for delivery in &r.deliveries {
            let _ = writeln!(
                out,
                "在途\t{}\t{}\t{}",
                delivery.id, delivery.time, delivery.text
            );
        }
        if let Some(p) = &r.passage {
            let _ = writeln!(out, "叙述\t{}\t{}\t{}", p.order, p.pov, p.text);
            for (n, subject) in &p.echoes {
                let _ = writeln!(out, "照应\t{n}\t{}", subject.as_deref().unwrap_or_default());
            }
            for (k, v) in &p.reveals {
                let _ = writeln!(out, "揭示\t{k}\t{v}");
            }
        }
        for reason in &r.reasons {
            let _ = writeln!(out, "依据\t{reason}");
        }
        for c in &r.changes {
            let _ = writeln!(out, "变化\t{}\t{}\t{}", c.key, display_before(c), c.after);
        }
    }
    for trace in run.threads() {
        let paid = trace.payoff.map_or("", |r| r.id.as_str());
        let _ = writeln!(
            out,
            "线索\t{}\t{}\t{}\t{}",
            trace.name,
            trace.setup.id,
            paid,
            trace.consequence()
        );
    }
    for (id, reason) in run.dormant {
        let _ = writeln!(out, "休眠\t{id}\t{reason}");
    }
    for issue in run.issues {
        let _ = writeln!(out, "错误\t{issue}");
    }
    out
}

pub fn display_before(c: &Change) -> String {
    c.before
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_else(|| "未登记".into())
}
