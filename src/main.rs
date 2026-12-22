use std::{
    env, fs,
    io::{self, Read, Write},
    process::ExitCode,
};
use storyworld_core::{
    Audit, Book, Context, Key, Options, Run, report::display_before, review_chapter, review_serial,
};

const USAGE: &str = "storyworld <作品.md 或文件流 -> [--omit 编号] [--until 时刻] [--why 编号] [--who 人物] [--where 地点] [--state] [--log]
storyworld <作品> --ai [--at 编号] [--view 人物] [--since 上次编号] [--focus 关键词] [--limit 字数]
storyworld <作品> --ai --view 读者 [--read-to 叙述序号] [--since 先前序号]
storyworld <作品> --check [--serial]
storyworld <作品> --audit\nstoryworld <作品> --threads [--omit 编号] [--until 时刻]
storyworld <作品> --brief 作者|人物名 [--at 截点编号]
storyworld <作品> --brief 读者 [--read-to 叙述序号]
storyworld <作品> --chapter 新幕.md [--at 截点编号] [--merged] [--serial]
省略截点取末尾，@开场 取开场前。--merged 将通过验证的合稿写到标准输出。";

fn read_source(file: &str) -> Result<String, String> {
    let mut source = String::new();
    if file == "-" {
        io::stdin()
            .read_to_string(&mut source)
            .map_err(|e| e.to_string())?;
    } else {
        source = fs::read_to_string(file).map_err(|e| format!("{file} · {e}"))?
    }
    Ok(source)
}

fn main() -> ExitCode {
    let mut out = io::stdout().lock();
    match run(&mut out).and_then(|_| Ok(out.flush()?)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe) =>
        {
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
fn run(out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let Some(file) = args.next() else {
        return Err(USAGE.into());
    };
    if file == "--help" {
        writeln!(out, "{USAGE}")?;
        return Ok(());
    }
    let mut args = args.peekable();
    if args.peek().is_some_and(|s| s == "--ai" || s == "--check") {
        let mode = args.next().unwrap();
        let source = read_source(&file)?;
        let book = Book::parse(&source)?;
        if mode == "--check" {
            let result = match args.next().as_deref() {
                None => book.run(&Options::default()),
                Some("--serial") if args.next().is_none() => book.run_serial(&Options::default()),
                _ => return Err(USAGE.into()),
            };
            if !result.ok() {
                return Err(result.issues[0].clone().into());
            }
            writeln!(out, "OK")?;
        } else {
            let result = book.run_serial(&Options::default());
            let opts: Vec<_> = args.collect();
            let context = Context::parse(opts.iter().map(String::as_str))?;
            writeln!(out, "{}", book.context(&result, &context)?)?;
        }
        return Ok(());
    }
    let mut opt = Options::default();
    let (mut who, mut place) = (None, None);
    let (mut state, mut log, mut why) = (false, false, None);
    let (mut brief, mut anchor, mut chapter, mut read_to) = (None, None, None, None);
    let mut ledger = false;
    let (mut audit, mut merged, mut serial) = (false, false, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--omit" => {
                opt.omit.insert(args.next().ok_or(USAGE)?);
            }
            "--until" => {
                opt.until = Some(
                    args.next()
                        .ok_or(USAGE)?
                        .parse()
                        .map_err(|_| "时刻必须为非负整数")?,
                )
            }
            "--why" => why = Some(args.next().ok_or(USAGE)?),
            "--who" => who = Some(args.next().ok_or(USAGE)?),
            "--where" => place = Some(args.next().ok_or(USAGE)?),
            "--threads" => ledger = true,
            "--audit" => audit = true,
            "--brief" => brief = Some(args.next().ok_or(USAGE)?),
            "--at" => anchor = Some(args.next().ok_or(USAGE)?),
            "--read-to" => {
                read_to = Some(
                    args.next()
                        .ok_or(USAGE)?
                        .parse()
                        .map_err(|_| "叙述序号必须为非负整数")?,
                )
            }
            "--chapter" => chapter = Some(args.next().ok_or(USAGE)?),
            "--merged" => merged = true,
            "--serial" => serial = true,
            "--state" => state = true,
            "--log" => log = true,
            _ => return Err(USAGE.into()),
        }
    }
    let source = read_source(&file)?;
    let at = anchor.as_deref().map(|s| if s == "@开场" { "" } else { s });
    let modes = [audit, ledger, chapter.is_some(), brief.is_some()]
        .into_iter()
        .filter(|x| *x)
        .count();
    if modes > 1
        || (at.is_some() && brief.is_none() && chapter.is_none())
        || ((merged || serial) && chapter.is_none())
        || (brief.as_deref() == Some("读者") && (at.is_some() || opt.until.is_some()))
        || (read_to.is_some() && brief.as_deref() != Some("读者"))
        || ((audit || chapter.is_some()) && (!opt.omit.is_empty() || opt.until.is_some()))
        || (modes > 0 && (log || state || why.is_some() || place.is_some() || who.is_some()))
    {
        return Err(USAGE.into());
    }
    if let Some(path) = chapter {
        if file == "-" && path == "-" {
            return Err("作品和新稿只能有一个从标准输入读取".into());
        }
        let fragment = read_source(&path)?;
        let check = if serial {
            review_serial
        } else {
            review_chapter
        };
        let review = check(&source, &fragment, at)?;
        if merged {
            write!(out, "{}", review.source)?
        } else {
            writeln!(out, "{}", review.summary)?
        }
        return Ok(());
    }
    let book = Book::parse(&source)?;
    if audit {
        let audit = Audit::new(book)?;
        let mut counts = std::collections::BTreeMap::new();
        for id in audit.definitions() {
            let impact = audit.check(id);
            *counts.entry(impact.category).or_insert(0usize) += 1;
            writeln!(out, "{id}\t{}\t{}", impact.category, impact.detail)?;
        }
        for (category, count) in counts {
            writeln!(out, "{category}　{count}")?
        }
        return Ok(());
    }
    let result = if brief.is_some() {
        book.run_serial(&opt)
    } else {
        book.run(&opt)
    };
    if ledger {
        return show_threads(out, &result);
    }
    if let Some(view) = brief {
        write!(out, "{}", book.brief(&result, at, &view, read_to)?)?;
        return Ok(());
    }
    let edges: usize = result.records.iter().map(|r| r.parents.len()).sum();
    let threads = result
        .state
        .keys()
        .filter(|k| matches!(k, Key::Thread(_)))
        .count();
    writeln!(
        out,
        "《{}》 · {} 件事 · {} 条因果边 · {} 条伏笔 · {} 项反应未触发",
        book.name,
        result.records.len(),
        edges,
        threads,
        result.dormant.len()
    )?;
    let trace = why.is_some();
    let records = if let Some(id) = why {
        let chain = result.causes(&id);
        if chain.is_empty() && result.ok() {
            return Err(format!("没有发生「{id}」").into());
        }
        chain
    } else {
        result.records.iter().collect()
    };
    for r in records {
        if who.as_ref().is_some_and(|a| !r.people.contains(a))
            || place.as_ref().is_some_and(|a| !r.locations.contains(a))
        {
            continue;
        }
        if !log && r.choice.is_none() && !trace && who.is_none() && place.is_none() {
            continue;
        }
        writeln!(
            out,
            "[{}] {} · {} {} {}",
            r.time,
            r.id,
            r.kind,
            r.text,
            r.choice.as_deref().unwrap_or("")
        )?;
        if !r.route.is_empty() {
            writeln!(out, "  打算 · {}", r.route.join(" → "))?
        }
        if !r.people.is_empty() || !r.locations.is_empty() {
            writeln!(
                out,
                "  {}　{}",
                r.people.iter().cloned().collect::<Vec<_>>().join("、"),
                r.locations.iter().cloned().collect::<Vec<_>>().join("、")
            )?;
        }
        if !r.parents.is_empty() {
            writeln!(
                out,
                "  ← {}",
                r.parents
                    .iter()
                    .map(|p| format!("{}·{p}", r.relation(p).label()))
                    .collect::<Vec<_>>()
                    .join("、")
            )?
        }
        if log || r.choice.is_some() {
            for s in &r.reasons {
                writeln!(out, "  {s}")?
            }
        }
        for c in &r.changes {
            writeln!(out, "  {} · {} → {}", c.key, display_before(c), c.after)?
        }
    }
    if state {
        for (key, value) in &result.state {
            writeln!(out, "{key}　{value}")?
        }
    }
    if log {
        for (id, reason) in &result.dormant {
            writeln!(out, "未触发 · {id} · {reason}")?;
        }
    }
    if !result.ok() {
        return Err(result.issues.join("\n").into());
    }
    writeln!(
        out,
        "{}",
        if opt.until.is_some() {
            "截至指定时刻，无冲突"
        } else {
            "合卷通过"
        }
    )?;
    Ok(())
}

fn show_threads(out: &mut impl Write, result: &Run) -> Result<(), Box<dyn std::error::Error>> {
    let traces = result.threads();
    writeln!(out, "共 {} 条已埋伏笔", traces.len())?;
    for trace in traces {
        writeln!(
            out,
            "{} · 埋于 {} · {}",
            trace.name, trace.setup.id, trace.setup.text
        )?;
        if let Some(paid) = trace.payoff {
            writeln!(
                out,
                "  收于 {} · {}　{}",
                paid.id,
                paid.text,
                trace.consequence()
            )?;
            let next = trace.next.iter().map(|r| r.id.as_str()).collect::<Vec<_>>();
            writeln!(out, "  后文直接引用 {} 次　{}", next.len(), next.join("、"))?;
        } else {
            writeln!(out, "  待回收")?
        }
    }
    if !result.ok() {
        return Err(result.issues.join("\n").into());
    }
    Ok(())
}
