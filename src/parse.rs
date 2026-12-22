use super::*;
use crate::syntax::{amount, instruction, number, positive, strvec, write};

impl Book {
    /// 既可传入纯规则，也可传入带有世界围栏的 Markdown。
    pub fn parse(input: &str) -> Result<Self> {
        let mut book = Self::default();
        let mut ids = BTreeMap::new();
        let input = input.trim_start_matches('\u{feff}');
        let markdown = input.lines().any(|s| s.trim().starts_with("```"));
        let mut inside = false;
        let mut prose = None;
        let mut defining = Vec::new();
        for (i, line) in input.lines().enumerate() {
            let line = line.trim();
            if line == "```世界" {
                if inside {
                    return Err(format!("第 {} 行重复打开世界围栏", i + 1));
                }
                inside = true;
                continue;
            }
            if inside && line == "```" {
                inside = false;
                prose = None;
                continue;
            }
            if markdown && !inside {
                if !line.is_empty() {
                    prose = (!line.starts_with(['#', '`']) && line != "---").then_some(line);
                }
                continue;
            }
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut words: Vec<_> = line.split_whitespace().collect();
            // 显式省略叙述文本时，沿用当前世界围栏前的一行正文。
            if matches!(words.as_slice(), ["叙述", _, _]) {
                words.push(prose.ok_or_else(|| {
                    format!("第 {} 行 · 请在叙述中写出文字，或在世界围栏前写正文", i + 1)
                })?);
            }
            let result = if !defining.is_empty() {
                if words == ["结束"] {
                    defining.clear();
                    Ok(())
                } else {
                    book.power_line(&defining, &words)
                }
            } else if words[0] == "能力" {
                book.start_power(&words).map(|list| defining = list)
            } else {
                book.read_line(i + 1, &words, &mut ids)
            };
            result.map_err(|e| format!("第 {} 行 · {e}", i + 1))?;
        }
        if inside {
            return Err("世界围栏未关闭".into());
        }
        if !defining.is_empty() {
            return Err("能力定义须以「结束」收尾".into());
        }
        if book.name.is_empty() || book.entries.is_empty() {
            return Err("缺少世界名或事件".into());
        }
        book.validate(&ids)?;
        Ok(book)
    }

    fn read_line(
        &mut self,
        line: usize,
        w: &[&str],
        ids: &mut BTreeMap<String, usize>,
    ) -> Result<()> {
        let mut agenda = None;
        let new_event = match w {
            ["自主", start, gap, end, id, a, depth, title @ ..] => {
                let (origin, period, stop) = cycle(start, gap, end)?;
                agenda = Some(Agenda::new(number(depth)?)?);
                Some((
                    Some(origin),
                    *id,
                    Some(a.to_string()),
                    title,
                    Some((period, stop)),
                ))
            }
            ["事件", t, id, title @ ..] => Some((Some(number(t)?), *id, None, title, None)),
            ["反应", id, title @ ..] => Some((None, *id, None, title, None)),
            ["抉择", t, id, a, title @ ..] => {
                Some((Some(number(t)?), *id, Some(a.to_string()), title, None))
            }
            ["周期", start, gap, end, id, title @ ..] => {
                let (first, step, last) = cycle(start, gap, end)?;
                Some((Some(first), *id, None, title, Some((step, last))))
            }
            _ => None,
        };
        if let Some((time, id, actor, title, cycle)) = new_event {
            if id.starts_with('@')
                || id.contains('/')
                || ids.insert(id.to_owned(), self.entries.len()).is_some()
            {
                return Err(format!("事件编号重复或保留「{id}」"));
            }
            self.entries.push(Event {
                id: id.into(),
                line,
                time,
                actor,
                agenda,
                cycle,
                text: title.join(" "),
                setting: BTreeSet::new(),
                body: Block::default(),
                options: vec![],
            });
            return Ok(());
        }
        if let ["结局", names @ ..] = w {
            if names.is_empty() {
                return Err("结局缺少事件编号".into());
            }
            self.endings.extend(strvec(names));
            return Ok(());
        }
        let Some(event) = self.entries.last_mut() else {
            return self.declare(w);
        };
        event.add_line(w)
    }

    fn declare(&mut self, w: &[&str]) -> Result<()> {
        let (key, val) = match w {
            ["世界", name @ ..] if self.name.is_empty() && !name.is_empty() => {
                self.name = name.join(" ");
                return Ok(());
            }
            ["地点", p] if self.places.insert(p.to_string()) => return Ok(()),
            ["路线", a, b, n] if a != b => (
                Key::Road(a.to_string(), b.to_string()),
                Value::Road {
                    duration: positive(n)?,
                    open: true,
                },
            ),
            ["人物", "全知" | "读者" | "作者", ..] => {
                return Err("全知、作者和读者为视角保留名".into());
            }
            ["人物", a, "待登场"] => (Key::Person(a.to_string()), Value::Absent),
            ["人物", a, p] => (Key::Person(a.to_string()), Value::At(p.to_string())),
            ["人物", a] => (Key::Person(a.to_string()), Value::At(String::new())),
            ["亲子", a, b] => (Key::Parent(a.to_string(), b.to_string()), Value::Known),
            ["婚姻", a, b] => (Key::marriage(a, b), Value::Married),
            ["市镇", p, n, money] => {
                self.define(Key::Population(p.to_string()), Value::Number(number(n)?))?;
                (Key::Funds(p.to_string()), Value::Number(number(money)?))
            }
            ["货物", p, k, qty, price] => {
                self.define(
                    Key::Stock(p.to_string(), k.to_string()),
                    Value::Number(number(qty)?),
                )?;
                self.define(
                    Key::Price(p.to_string(), k.to_string()),
                    Value::Number(number(price)?),
                )?;
                (
                    Key::Shortfall(p.to_string(), k.to_string()),
                    Value::Number(0),
                )
            }
            [
                "性格" | "属性" | "关系" | "资源" | "状态" | "得知" | "猜测" | "取得" | "真相"
                | "听说" | "掌握" | "势力" | "技术",
                ..,
            ] => write(w)?,
            _ => return Err(format!("未知或重复声明「{}」", w.join(" "))),
        };
        self.define(key, val)
    }

    fn define(&mut self, key: Key, val: Value) -> Result<()> {
        if let Value::Number(n) = val {
            key.check_number(n)?;
        }
        if self.initial.insert(key.clone(), val).is_some() {
            return Err(format!("{key} 重复定义"));
        }
        Ok(())
    }
}

fn cycle(start: &str, step: &str, end: &str) -> Result<(Tick, Tick, Tick)> {
    let bounds = (number(start)?, positive(step)?, number(end)?);
    if bounds.0 > bounds.2 {
        return Err("周期结束时间早于开始时间".into());
    }
    Ok(bounds)
}

impl Event {
    fn add_line(&mut self, w: &[&str]) -> Result<()> {
        if let ["场景", places @ ..] = w {
            if places.is_empty() || !self.options.is_empty() || !self.setting.is_empty() {
                return Err("场景须列出涉及地点，每件事在方案前标注一次".into());
            }
            self.setting.extend(strvec(places));
            return Ok(());
        }
        if let Some(agenda) = &mut self.agenda {
            if let ["行动", name, cost] = w {
                if *name == "暂缓" || self.options.iter().any(|o| o.name == *name) {
                    return Err(format!("行动名称重复或保留「{name}」"));
                }
                self.options.push(OptionBlock {
                    name: name.to_string(),
                    cost: amount(cost)?,
                    body: Block::default(),
                });
                return Ok(());
            }
            if matches!(w.first(), Some(&"目标") | Some(&"偏好")) {
                if !self.options.is_empty() {
                    return Err("目标和偏好需要在行动前声明".into());
                }
                return agenda.add(w);
            }
        }
        if let ["方案", name] = w {
            if self.actor.is_none()
                || self.agenda.is_some()
                || self.options.iter().any(|o| o.name == *name)
            {
                return Err("方案只能属于抉择，且名称不能重复".into());
            }
            self.options.push(OptionBlock {
                name: name.to_string(),
                cost: 0,
                body: Block::default(),
            });
            return Ok(());
        }
        let body = self
            .options
            .last_mut()
            .map(|o| &mut o.body)
            .unwrap_or(&mut self.body);
        instruction(body, w)
    }
}
