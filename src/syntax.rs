use super::*;

pub(super) fn number<T: std::str::FromStr>(s: &str) -> Result<T> {
    s.parse().map_err(|_| format!("无效整数「{s}」"))
}
pub(super) fn positive(s: &str) -> Result<Tick> {
    let t = number(s)?;
    if t == 0 {
        return Err("所需时间必须为正".into());
    }
    Ok(t)
}
pub(super) fn amount(s: &str) -> Result<i64> {
    let n = number(s)?;
    if n <= 0 {
        return Err("数量必须为正整数".into());
    }
    Ok(n)
}
pub(super) fn strvec(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

pub(super) fn metric(parts: &[&str]) -> Result<Key> {
    Ok(match parts {
        ["属性", a, k] => Key::Attribute(a.to_string(), k.to_string()),
        ["性格", a, k] => Key::Trait(a.to_string(), k.to_string()),
        ["关系", a, b, k] => Key::Relation(a.to_string(), b.to_string(), k.to_string()),
        ["人口", p] => Key::Population(p.to_string()),
        ["公款", p] => Key::Funds(p.to_string()),
        ["单价", p, g] => Key::Price(p.to_string(), g.to_string()),
        ["库存", p, g] => Key::Stock(p.to_string(), g.to_string()),
        ["缺口", p, g] => Key::Shortfall(p.to_string(), g.to_string()),
        ["势力", p, g] => Key::Influence(p.to_string(), g.to_string()),
        ["资源", k] => Key::Resource(k.to_string()),
        _ => return Err("需要有效的数值字段和参数".into()),
    })
}
pub(super) fn test(parts: &[&str]) -> Result<Condition> {
    use Condition::*;
    Ok(match parts {
        ["真相", topic, text] => Is(
            Key::Truth(topic.to_string()),
            Value::Label(text.to_string()),
        ),
        ["认定", a, topic, text] => Believes(a.to_string(), topic.to_string(), text.to_string()),
        ["查实", a, topic, text] => Is(
            Key::Opinion(a.to_string(), topic.to_string()),
            Value::Witnessed(text.to_string()),
        ),
        ["亲子", a, b] => Is(Key::Parent(a.to_string(), b.to_string()), Value::Known),
        ["婚姻", a, b] => Is(Key::marriage(a, b), Value::Married),
        ["技术", p, k] => Is(Key::Technology(p.to_string(), k.to_string()), Value::Known),
        ["路况", a, b, status @ ("通行" | "封闭")] => {
            RoadOpen(Key::Road(a.to_string(), b.to_string()), *status == "通行")
        }
        ["身处", a, p] => Present(p.to_string(), vec![a.to_string()]),
        ["选择", id, name] => Choice(id.to_string(), name.to_string()),
        ["状态", k, v] => Is(Key::State(k.to_string()), Value::Label(v.to_string())),
        ["知情", a, k] => Is(Key::Knowledge(a.to_string(), k.to_string()), Value::Known),
        ["已排除", a, k] => Is(Key::Belief(a.to_string(), k.to_string()), Value::Rejected),
        ["猜测", a, k] => Is(Key::Belief(a.to_string(), k.to_string()), Value::Known),
        ["持有", item, a] => Is(Key::Item(item.to_string()), Value::Held(a.to_string())),
        ["伏笔", k] => Is(Key::Thread(k.to_string()), Value::Planted),
        ["已回收", k] => Is(Key::Thread(k.to_string()), Value::Paid),
        [key @ .., op, n] => {
            let cmp = match *op {
                "=" | "==" => Compare::Eq,
                "!=" => Compare::Ne,
                ">" => Compare::Gt,
                ">=" => Compare::Ge,
                "<" => Compare::Lt,
                "<=" => Compare::Le,
                _ => return Err("不认识的条件或比较符".into()),
            };
            Number(metric(key)?, cmp, number(n)?)
        }
        _ => return Err("条件格式错误".into()),
    })
}

pub(super) fn write(parts: &[&str]) -> Result<(Key, Value)> {
    Ok(match parts {
        ["真相", topic, text] => (
            Key::Truth(topic.to_string()),
            Value::Label(text.to_string()),
        ),
        ["听说", a, topic, text] => (
            Key::Opinion(a.to_string(), topic.to_string()),
            Value::Reported(text.to_string()),
        ),
        ["掌握", a, k] => (Key::Power(a.to_string(), k.to_string()), Value::Ready(0)),
        ["技术", p, k] => (Key::Technology(p.to_string(), k.to_string()), Value::Known),
        ["得知", a, k] => (Key::Knowledge(a.to_string(), k.to_string()), Value::Known),
        ["猜测", a, k] => (Key::Belief(a.to_string(), k.to_string()), Value::Known),
        ["取得", item, a] => (Key::Item(item.to_string()), Value::Held(a.to_string())),
        ["设置" | "状态", k, v] => (Key::State(k.to_string()), Value::Label(v.to_string())),
        ["伏笔", k] => (Key::Thread(k.to_string()), Value::Planted),
        ["回收", k] => (Key::Thread(k.to_string()), Value::Paid),
        [key @ .., n] => (metric(key)?, Value::Number(number(n)?)),
        _ => return Err("初始值或事件效果格式错误".into()),
    })
}

pub(super) fn instruction(block: &mut Block, words: &[&str]) -> Result<()> {
    match words {
        ["叙述", order, pov, text @ ..] if !text.is_empty() && block.narration.is_none() => {
            block.narration = Some(Narration {
                order: positive(order)?,
                pov: pov.to_string(),
                text: text.join(" "),
                topics: vec![],
                quotes: vec![],
                echoes: vec![],
            });
        }
        ["照应", order, topic @ ..] if topic.len() <= 1 => {
            let page = block.narration.as_mut().ok_or("请先写叙述，再写照应")?;
            let n = positive(order)?;
            if n >= page.order {
                return Err(format!("只能照应更早的叙述，{n} 未在 {} 之前", page.order));
            }
            let target = (n, topic.first().map(|s| s.to_string()));
            if page.echoes.contains(&target) {
                return Err(format!("重复照应第 {n} 段"));
            }
            page.echoes.push(target);
        }
        [op @ ("揭示" | "引用"), names @ ..] if !names.is_empty() => {
            let scene = block
                .narration
                .as_mut()
                .ok_or("先写叙述和视角，再列出要揭示或引用的内容")?;
            let list = if *op == "揭示" {
                &mut scene.topics
            } else {
                &mut scene.quotes
            };
            for name in names {
                if list.iter().any(|s| s == name) {
                    return Err(format!("重复{op}「{name}」"));
                }
                list.push(name.to_string())
            }
        }
        ["需要", ids @ ..] if !ids.is_empty() => {
            block
                .conditions
                .extend(ids.iter().map(|id| Condition::After(id.to_string(), 0)));
        }
        ["等待", id, n] => block
            .conditions
            .push(Condition::After(id.to_string(), positive(n)?)),
        ["在", location, people @ ..] if !people.is_empty() => block
            .conditions
            .push(Condition::Present(location.to_string(), strvec(people))),
        ["同场", people @ ..] if people.len() >= 2 => {
            block.conditions.push(Condition::Together(strvec(people)))
        }
        ["参与", people @ ..] if !people.is_empty() => {
            block.conditions.push(Condition::Active(strvec(people)))
        }
        ["当", parts @ ..] => block.conditions.push(test(parts)?),
        _ => block.effects.push(effect(words)?),
    }
    Ok(())
}

fn effect(words: &[&str]) -> Result<Effect> {
    use Effect::*;
    Ok(match words {
        ["改变", key @ .., n] => {
            let key = metric(key)?;
            if matches!(key, Key::Shortfall(..)) {
                return Err("缺口由结市计算".into());
            }
            Add(key, number(n)?)
        }
        ["忘记", a, k] => Write(
            Key::Knowledge(a.to_string(), k.to_string()),
            Value::Forgotten,
        ),
        ["查证", a, k] => Verify(a.to_string(), k.to_string()),
        ["转述", a, b, k] => Relay(a.to_string(), b.to_string(), k.to_string(), 0),
        ["转述", a, b, k, delay] => Relay(
            a.to_string(),
            b.to_string(),
            k.to_string(),
            positive(delay)?,
        ),
        ["成婚", a, b] => Marry(a.to_string(), b.to_string(), true),
        ["离异", a, b] => Marry(a.to_string(), b.to_string(), false),
        ["出生", child, p, parents @ ..] if !parents.is_empty() => Birth(
            child.to_string(),
            if *p == "-" {
                String::new()
            } else {
                p.to_string()
            },
            strvec(parents),
        ),
        ["离世", a] => Die(a.to_string()),
        ["继承", item, a, b] => Inherit(item.to_string(), a.to_string(), b.to_string()),
        ["传授", a, b, k, n] => Teach(a.to_string(), b.to_string(), k.to_string(), amount(n)?),
        ["施展", a, k] => Cast(a.to_string(), k.to_string()),
        ["结市", p, g, share, step] => {
            Market(p.to_string(), g.to_string(), amount(share)?, amount(step)?)
        }
        ["贸易", a, b, g, n] => Trade(a.to_string(), b.to_string(), g.to_string(), amount(n)?),
        ["迁移", a, b, n] => Migrate(a.to_string(), b.to_string(), amount(n)?),
        [op @ ("封路" | "开路"), a, b] => {
            SetRoad(Key::Road(a.to_string(), b.to_string()), *op == "开路")
        }
        ["传播", a, b, k] => Spread(a.to_string(), b.to_string(), k.to_string()),
        ["排除", a, k] => Reject(a.to_string(), k.to_string()),
        ["冲突", why @ ..] if !why.is_empty() => Conflict(why.join(" ")),
        ["移交", item, a, b] => Pass(item.to_string(), a.to_string(), b.to_string()),
        ["用尽", item, a] => Spend(item.to_string(), a.to_string()),
        ["告知", a, b, k] => Tell(a.to_string(), b.to_string(), k.to_string(), 0),
        ["传讯", a, b, k, dt] => Tell(a.to_string(), b.to_string(), k.to_string(), positive(dt)?),
        ["出发", a, b] => Depart(a.to_string(), b.to_string()),
        ["登场", a] => Enter(a.to_string(), String::new()),
        ["登场", a, p] => Enter(a.to_string(), p.to_string()),
        ["退场", a] => Leave(a.to_string()),
        [
            "得知" | "猜测" | "设置" | "取得" | "伏笔" | "回收" | "真相" | "听说" | "掌握" | "技术",
            ..,
        ] => {
            let (k, v) = write(words)?;
            if matches!(v, Value::Number(_)) {
                return Err("效果格式错误".into());
            }
            Write(k, v)
        }
        _ => return Err(format!("未知指令或参数错误「{}」", words.join(" "))),
    })
}
