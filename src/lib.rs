//! 同一份世界规则供命令行与浏览器使用。每次重演都从作品初值开始。
mod audit;
mod brief;
mod condition;
mod context;
pub use context::Context;
mod effect;
mod family;
mod narrative;
mod parse;
mod plan;
mod power;
mod society;
mod state;
mod syntax;
mod threads;
pub use audit::{Audit, Impact};
pub use threads::ThreadTrace;
mod chapter;
pub use chapter::{Chapter, review_chapter, review_serial};
use narrative::Narration;
pub use narrative::Passage;
use plan::Agenda;
use power::Power;
pub use state::{Key, Value};
pub mod report;
mod rules;
mod run;
mod validate;
mod validate_effect;
#[cfg(target_arch = "wasm32")]
mod wasm;

use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, String>;
type Tick = u64;

#[derive(Debug, Clone, Copy)]
enum Compare {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
}

#[derive(Debug, Clone)]
enum Condition {
    After(String, Tick),
    Choice(String, String),
    Is(Key, Value),
    Number(Key, Compare, i64),
    Present(String, Vec<String>),
    Together(Vec<String>),
    Active(Vec<String>),
    Believes(String, String, String),
    RoadOpen(Key, bool),
}

#[derive(Debug, Clone)]
enum Effect {
    Write(Key, Value),
    Add(Key, i64),
    Pass(String, String, String),
    Spend(String, String),
    Tell(String, String, String, Tick),
    Depart(String, String),
    Arrive(String, String),
    Enter(String, String),
    Leave(String),
    Reject(String, String),
    Conflict(String),
    Verify(String, String),
    Relay(String, String, String, Tick),
    Die(String),
    Marry(String, String, bool),
    Birth(String, String, Vec<String>),
    Inherit(String, String, String),
    Teach(String, String, String, i64),
    Cast(String, String),
    Market(String, String, i64, i64),
    Trade(String, String, String, i64),
    Migrate(String, String, i64),
    Spread(String, String, String),
    SetRoad(Key, bool),
}

#[derive(Debug, Clone, Default)]
struct Block {
    conditions: Vec<Condition>,
    effects: Vec<Effect>,
    narration: Option<Narration>,
}

#[derive(Debug, Clone)]
struct OptionBlock {
    name: String,
    cost: i64,
    body: Block,
}

#[derive(Debug, Clone)]
struct Event {
    id: String,
    line: usize,
    text: String,
    setting: BTreeSet<String>,
    time: Option<Tick>,
    cycle: Option<(Tick, Tick)>,
    actor: Option<String>,
    body: Block,
    options: Vec<OptionBlock>,
    agenda: Option<Agenda>,
}

#[derive(Debug, Default)]
pub struct Book {
    pub name: String,
    places: BTreeSet<String>,
    initial: BTreeMap<Key, Value>,
    entries: Vec<Event>,
    endings: Vec<String>,
    powers: BTreeMap<(String, String), Power>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub key: Key,
    pub before: Option<Value>,
    pub after: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub id: String,
    pub time: Tick,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Required,
    Read,
    Decision,
    Overwrite,
}

impl Relation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Required => "必要前因",
            Self::Read => "状态来源",
            Self::Decision => "决策依据",
            Self::Overwrite => "状态覆盖",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub time: Tick,
    pub id: String,
    pub text: String,
    pub people: BTreeSet<String>,
    pub locations: BTreeSet<String>,
    pub kind: &'static str,
    pub actor: Option<String>,
    pub choice: Option<String>,
    pub route: Vec<String>,
    pub deliveries: Vec<Delivery>,
    pub passage: Option<Passage>,
    pub parents: BTreeSet<String>,
    // 保留既有 parents 接口。普通状态读取不需要再存一份编号。
    pub(crate) relations: BTreeMap<String, Relation>,
    pub reasons: Vec<String>,
    pub changes: Vec<Change>,
}

impl Record {
    pub fn relation(&self, parent: &str) -> Relation {
        self.relations
            .get(parent)
            .copied()
            .unwrap_or(Relation::Read)
    }

    fn require(&mut self, id: &str) {
        self.parents.insert(id.into());
        self.relations.insert(id.into(), Relation::Required);
    }
}

#[derive(Default, Debug, Clone)]
pub struct Options {
    pub omit: BTreeSet<String>,
    pub until: Option<Tick>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Run {
    pub records: Vec<Record>,
    pub state: BTreeMap<Key, Value>,
    pub issues: Vec<String>,
    pub dormant: BTreeMap<String, String>,
}

impl Run {
    pub fn ok(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn causes(&self, id: &str) -> Vec<&Record> {
        let mut seen = BTreeSet::from([id.to_owned()]);
        let mut chain = Vec::new();
        for r in self.records.iter().rev() {
            if seen.contains(&r.id) {
                seen.extend(r.parents.iter().cloned());
                chain.push(r);
            }
        }
        chain.reverse();
        chain
    }
}
