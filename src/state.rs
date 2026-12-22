use super::Tick;
use std::fmt::{self, Display};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Person(String),
    Trait(String, String),
    Attribute(String, String),
    Relation(String, String, String),
    Resource(String),
    State(String),
    Knowledge(String, String),
    Belief(String, String),
    Item(String),
    Thread(String),
    Truth(String),
    Opinion(String, String),
    Parent(String, String),
    Marriage(String, String),
    Power(String, String),
    Population(String),
    Funds(String),
    Stock(String, String),
    Price(String, String),
    Shortfall(String, String),
    Influence(String, String),
    Technology(String, String),
    Road(String, String),
}

impl Key {
    pub(super) fn marriage(a: &str, b: &str) -> Self {
        if a <= b {
            Self::Marriage(a.into(), b.into())
        } else {
            Self::Marriage(b.into(), a.into())
        }
    }

    // 待登场人物允许预置初值，登场后才可用于判断。
    pub(super) fn owners(&self) -> impl Iterator<Item = &String> {
        match self {
            Self::Attribute(a, _) | Self::Trait(a, _) => [Some(a), None],
            Self::Relation(a, b, _) => [Some(a), Some(b)],
            _ => [None, None],
        }
        .into_iter()
        .flatten()
    }

    pub(super) fn numeric(&self) -> bool {
        matches!(
            self,
            Self::Resource(_)
                | Self::Trait(..)
                | Self::Attribute(..)
                | Self::Relation(..)
                | Self::Population(_)
                | Self::Funds(_)
                | Self::Stock(..)
                | Self::Price(..)
                | Self::Shortfall(..)
                | Self::Influence(..)
        )
    }

    pub(super) fn check_number(&self, n: i64) -> Result<(), String> {
        if matches!(self, Self::Price(..)) && n < 1 {
            return Err(format!("{self} 不得低于 1"));
        }
        if matches!(
            self,
            Self::Resource(_)
                | Self::Population(_)
                | Self::Funds(_)
                | Self::Stock(..)
                | Self::Shortfall(..)
        ) && n < 0
        {
            return Err(format!("{self} 不足，不能变为 {n}"));
        }
        Ok(())
    }
}

impl Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Person(a) => write!(f, "位置 {a}"),
            Self::Attribute(a, k) => write!(f, "属性 {a} {k}"),
            Self::Trait(a, k) => write!(f, "性格 {a} {k}"),
            Self::Relation(a, b, k) => write!(f, "关系 {a} → {b} {k}"),
            Self::Resource(k) => write!(f, "资源 {k}"),
            Self::State(k) => write!(f, "状态 {k}"),
            Self::Knowledge(a, k) => write!(f, "知情 {a} {k}"),
            Self::Belief(a, k) => write!(f, "猜想 {a} {k}"),
            Self::Item(k) => write!(f, "物品 {k}"),
            Self::Thread(k) => write!(f, "伏笔 {k}"),
            Self::Truth(k) => write!(f, "真相 {k}"),
            Self::Opinion(a, k) => write!(f, "认知 {a} {k}"),
            Self::Parent(a, b) => write!(f, "亲子 {a} → {b}"),
            Self::Marriage(a, b) => write!(f, "婚姻 {a} ↔ {b}"),
            Self::Power(a, k) => write!(f, "能力 {a} {k}"),
            Self::Population(p) => write!(f, "人口 {p}"),
            Self::Funds(p) => write!(f, "公款 {p}"),
            Self::Stock(p, k) => write!(f, "库存 {p} {k}"),
            Self::Price(p, k) => write!(f, "单价 {p} {k}"),
            Self::Shortfall(p, k) => write!(f, "缺口 {p} {k}"),
            Self::Influence(p, k) => write!(f, "势力 {p} {k}"),
            Self::Road(from, to) => write!(f, "路况 {from} → {to}"),
            Self::Technology(p, k) => write!(f, "技术 {p} {k}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Absent,
    At(String),
    Traveling(String, String, Tick),
    Road { duration: Tick, open: bool },
    Gone,
    Dead,
    Number(i64),
    Label(String),
    Known,
    Forgotten,
    Rejected,
    Reported(String),
    Witnessed(String),
    Married,
    Bereaved,
    Separated,
    Ready(Tick),
    Held(String),
    Spent,
    Planted,
    Paid,
}

impl Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Absent => "未登场",
            Self::At(p) if p.is_empty() => "未限定地点",
            Self::At(p) | Self::Label(p) | Self::Held(p) => p,
            Self::Road { duration, open } => {
                return write!(f, "{} · {duration} 格", if *open { "通行" } else { "封闭" });
            }
            Self::Traveling(a, b, t) => return write!(f, "{a} → {b}，{t} 抵达"),
            Self::Gone => "已退场",
            Self::Dead => "已离世",
            Self::Number(n) => return write!(f, "{n}"),
            Self::Rejected => "已排除",
            Self::Forgotten => "已忘记",
            Self::Known => "已记录",
            Self::Reported(text) => return write!(f, "听闻 · {text}"),
            Self::Witnessed(text) => return write!(f, "查实 · {text}"),
            Self::Married => "在婚",
            Self::Bereaved => "丧偶",
            Self::Separated => "解除",
            Self::Ready(0) => "已掌握",
            Self::Ready(t) => return write!(f, "{t} 起可用"),
            Self::Spent => "已耗尽",
            Self::Planted => "待回收",
            Self::Paid => "已回收",
        };
        f.write_str(text)
    }
}
