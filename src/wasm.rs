use super::*;
use std::cell::RefCell;

thread_local! {
    static BUFFER:RefCell<Vec<u8>>=const {RefCell::new(Vec::new())};
    static AUDIT:RefCell<Option<Audit>>=const {RefCell::new(None)};
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve_input(size: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|bytes| {
        bytes.resize(size, 0);
        bytes.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn report_ptr() -> *const u8 {
    BUFFER.with_borrow(|bytes| bytes.as_ptr())
}

// 每个导出在自己的实例缓冲区内处理 UTF-8。返回后调用方重新获取内存地址。
fn request(run: impl FnOnce(&str) -> Result<String>) -> usize {
    BUFFER.with_borrow_mut(|bytes| {
        let output = std::str::from_utf8(bytes)
            .map_err(|_| "输入不是 UTF-8".to_string())
            .and_then(run)
            .unwrap_or_else(|e| format!("错误\t{e}"));
        *bytes = output.into_bytes();
        bytes.len()
    })
}

fn field<'a>(s: &mut &'a str) -> Result<&'a str> {
    let (field, rest) = s.split_once('\n').ok_or("调用缺少参数")?;
    *s = rest;
    Ok(field)
}

fn optional_number(s: &str) -> Result<Option<Tick>> {
    if s.is_empty() {
        Ok(None)
    } else {
        s.parse().map(Some).map_err(|_| "无效的时刻或叙述号".into())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn simulate() -> usize {
    request(|mut input| {
        let omit = field(&mut input)?
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let until = optional_number(field(&mut input)?)?;
        Ok(report::report(input, &Options { omit, until }))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn context() -> usize {
    request(|mut input| {
        let omit = field(&mut input)?
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let q = Context::parse(field(&mut input)?.split_whitespace())?;
        let book = Book::parse(input)?;
        let run = book.run_serial(&Options { omit, until: None });
        book.context(&run, &q)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn brief() -> usize {
    request(|mut input| {
        let omit = field(&mut input)?
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let through = field(&mut input)?;
        let view = field(&mut input)?;
        let read_to = optional_number(field(&mut input)?)?;
        let book = Book::parse(input)?;
        let run = book.run_serial(&Options { omit, until: None });
        let at = if view == "读者" {
            None
        } else {
            Some(through)
        };
        book.brief(&run, at, view, read_to)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn review() -> usize {
    submit(false)
}

#[unsafe(no_mangle)]
pub extern "C" fn review_serial_chapter() -> usize {
    submit(true)
}

fn submit(serial: bool) -> usize {
    request(|mut input| {
        let through = field(&mut input)?;
        let bytes = field(&mut input)?
            .parse::<usize>()
            .map_err(|_| "原稿长度无效")?;
        let (source, extra) = input.split_at_checked(bytes).ok_or("原稿长度不符")?;
        let check = if serial {
            review_serial
        } else {
            review_chapter
        };
        let candidate = check(source, extra, Some(through))?;
        Ok(format!(
            "通过\t{}\t{}\n{}",
            candidate.first_event,
            candidate.summary.replace('\n', "　"),
            candidate.source
        ))
    })
}

// 批量试删只解析一次原稿，各次运行使用独立的世界状态。
#[unsafe(no_mangle)]
pub extern "C" fn start_audit() -> usize {
    end_audit();
    request(|input| {
        let audit = Audit::new(Book::parse(input)?)?;
        AUDIT.with_borrow_mut(|slot| *slot = Some(audit));
        Ok(String::new())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn audit_one() -> usize {
    request(|id| {
        AUDIT.with_borrow(|slot| {
            let audit = slot.as_ref().ok_or("请先载入试删稿")?;
            let impact = audit.check(id);
            Ok(format!("{}\t{}", impact.category, impact.detail))
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn end_audit() {
    AUDIT.with_borrow_mut(|slot| *slot = None);
}
