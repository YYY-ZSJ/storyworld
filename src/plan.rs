use super::*;
use crate::{
    rules::Pending,
    run::Engine,
    syntax::{amount, number, test},
};

const MAX_DEPTH: usize = 6;
const MAX_BRANCHES: usize = 8192;
const MAX_BOOK_ATTEMPTS: usize = 1_000_000;

#[derive(Debug, Clone)]
pub(super) struct Agenda {
    depth: usize,
    pub goals: Vec<Goal>,
}

#[derive(Debug, Clone)]
pub(super) struct Goal {
    name: String,
    weight: i64,
    pub condition: Condition,
    pub modifiers: Vec<(i64, Condition)>,
}

// 只允许在推演中使用角色可以预见的直接效果。查证真相、他人反应留给真实时间线。
pub(super) fn validate_action(effect: &Effect, who: &str) -> Result<()> {
    match effect {
        Effect::Add(Key::Trait(a, _) | Key::Attribute(a, _) | Key::Relation(a, _, _), _)
        | Effect::Cast(a, _)
        | Effect::Depart(a, _)
        | Effect::Spend(_, a)
            if a == who =>
        {
            Ok(())
        }
        Effect::Write(Key::State(_), _) | Effect::Add(Key::Resource(_) | Key::Influence(..), _) => {
            Ok(())
        }
        _ => Err(format!(
            "{who} 的自主行动只能影响本人、持有物、公共资源、势力或状态，间接后果请用反应"
        )),
    }
}

impl Agenda {
    pub fn new(depth: usize) -> Result<Self> {
        if !(1..=MAX_DEPTH).contains(&depth) {
            return Err(format!("规划深度需要在 1 至 {MAX_DEPTH} 之间"));
        }
        Ok(Self {
            depth,
            goals: vec![],
        })
    }

    pub fn add(&mut self, w: &[&str]) -> Result<()> {
        match w {
            ["目标", name, weight, parts @ ..] => {
                if self.goals.iter().any(|g| g.name == *name) {
                    return Err(format!("重复目标 {name}"));
                }
                self.goals.push(Goal {
                    name: name.to_string(),
                    weight: amount(weight)?,
                    condition: test(parts)?,
                    modifiers: vec![],
                });
            }
            ["偏好", delta, parts @ ..] => {
                self.goals
                    .last_mut()
                    .ok_or("偏好要写在所属目标之后")?
                    .modifiers
                    .push((number(delta)?, test(parts)?));
            }
            _ => return Err("目标后需要名称、权重和条件，偏好后需要权重变化和条件".into()),
        }
        Ok(())
    }

    fn priorities<'g>(
        &'g self,
        e: &Engine,
        ev: &Event,
        tx: &mut Pending,
    ) -> Vec<(&'g Condition, i128)> {
        self.goals
            .iter()
            .map(|goal| {
                let mut weight = i128::from(goal.weight);
                for (delta, rule) in &goal.modifiers {
                    let mut probe = Pending::new(ev, tx.record.time, "权衡");
                    let reason = match probe.check(e, rule) {
                        Ok(()) => {
                            weight += i128::from(*delta);
                            format!("{}，权重 {delta:+}", probe.record.reasons.join("、"))
                        }
                        Err(reason) => format!("条件未满足，{reason}"),
                    };
                    tx.record.parents.extend(probe.record.parents);
                    tx.record.reasons.push(format!("{} · {reason}", goal.name));
                }
                tx.record
                    .reasons
                    .push(format!("目标「{}」当前权重 {weight}", goal.name));
                (&goal.condition, weight)
            })
            .collect()
    }

    pub fn decide<'b>(&self, e: &mut Engine, ev: &'b Event, tx: &mut Pending) -> Result<&'b Block> {
        let actor = ev.actor.as_ref().expect("自主行动有主体");
        if let Some(Value::Traveling(_, to, t)) = e.run.state.get(&Key::Person(actor.clone())) {
            tx.record
                .reasons
                .push(format!("仍在前往 {to} 的路上，时刻 {t} 抵达"));
            tx.record.choice = Some("暂缓".into());
            return Ok(&ev.body);
        }
        let mut shadow = Engine::new(e.book, e.run.state.clone());
        shadow.source = e.source.clone();
        let mut search = Search {
            world: shadow,
            event: ev,
            goals: self.priorities(e, ev, tx),
            depth: self.depth,
            tested: 0,
            dependencies: BTreeSet::new(),
            notes: vec![],
        };
        let best = search.explore(tx.record.time, self.depth)?;
        e.plans_tested += search.tested;
        if e.plans_tested > MAX_BOOK_ATTEMPTS {
            return Err(format!(
                "全书试算超过 {MAX_BOOK_ATTEMPTS} 次，请缩短时段或降低规划深度"
            ));
        }
        tx.record.parents.extend(search.dependencies);
        tx.record.reasons.extend(search.notes);
        tx.record.route = best
            .path
            .iter()
            .map(|&i| ev.options[i].name.clone())
            .collect();
        tx.record.reasons.push(format!(
            "本轮最优净分 {}，试算 {} 次",
            best.score, search.tested
        ));
        let Some(&index) = best.path.first() else {
            tx.record.choice = Some("暂缓".into());
            return Ok(&ev.body);
        };
        let option = &ev.options[index];
        tx.record.choice = Some(option.name.clone());
        for c in &option.body.conditions {
            tx.check(e, c)?;
        }
        Ok(&option.body)
    }
}

struct Route {
    score: i128,
    path: Vec<usize>,
}

struct Search<'a, 'b> {
    world: Engine<'a>,
    event: &'b Event,
    goals: Vec<(&'b Condition, i128)>,
    depth: usize,
    tested: usize,
    dependencies: BTreeSet<String>,
    notes: Vec<String>,
}

impl Search<'_, '_> {
    fn score(&mut self, t: Tick) -> i128 {
        let mut probe = Pending::new(self.event, t, "估值");
        let mut total = 0;
        for &(rule, weight) in &self.goals {
            if probe.check(&self.world, rule).is_ok() {
                total += weight;
            }
        }
        self.dependencies.extend(probe.record.parents);
        total
    }

    fn attempt(&mut self, t: Tick, index: usize) -> Result<Vec<Change>> {
        let step = &self.event.options[index].body;
        let mut tx = Pending::new(self.event, t, "计划");
        let outcome = step
            .conditions
            .iter()
            .try_for_each(|c| tx.check(&self.world, c))
            .and_then(|()| {
                step.effects
                    .iter()
                    .try_for_each(|eff| tx.apply(&self.world, eff))
            });
        self.dependencies.extend(tx.record.parents);
        outcome?;
        Ok(tx.record.changes)
    }

    fn can_continue(&mut self, t: Tick) -> bool {
        let mut probe = Pending::new(self.event, t, "继续计划");
        let ok = self
            .event
            .body
            .conditions
            .iter()
            .all(|c| probe.check(&self.world, c).is_ok());
        self.dependencies.extend(probe.record.parents);
        ok
    }

    // 每条候选路径的试算只作用于副本。回溯时恢复全部字段。
    fn project(
        &mut self,
        t: Tick,
        arrival: Tick,
        depth: usize,
        changes: Vec<Change>,
    ) -> Result<Route> {
        let (interval, last) = self.event.cycle.expect("自主行动有时间窗");
        for c in &changes {
            let projected = match &c.after {
                Value::Traveling(_, to, _) => Value::At(to.clone()),
                v => v.clone(),
            };
            self.world.run.state.insert(c.key.clone(), projected);
        }
        let slots = (arrival - t).div_ceil(interval).max(1);
        let next = slots
            .checked_mul(interval)
            .and_then(|n| t.checked_add(n))
            .filter(|next| *next <= last);
        let candidate = self.explore(
            next.unwrap_or(arrival),
            if next.is_some() { depth - 1 } else { 0 },
        );
        for change in changes {
            if let Some(v) = change.before {
                self.world.run.state.insert(change.key, v);
            } else {
                self.world.run.state.remove(&change.key);
            }
        }

        candidate
    }

    fn explore(&mut self, t: Tick, depth: usize) -> Result<Route> {
        let current = self.score(t);
        let mut best = Route {
            score: current,
            path: vec![],
        };
        let root = depth == self.depth;
        if root {
            self.notes.push(format!("维持现状得 {current} 分"));
        }
        if depth == 0 || (!root && !self.can_continue(t)) {
            return Ok(best);
        }
        // 每步都有正成本。已达到全部正权重且避开全部负权重时，可以停止探索这条分支。
        if !root
            && current
                == self
                    .goals
                    .iter()
                    .map(|(_, weight)| (*weight).max(0))
                    .sum::<i128>()
        {
            return Ok(best);
        }
        let (_, last) = self.event.cycle.expect("自主行动有时间窗");
        for index in 0..self.event.options.len() {
            self.tested += 1;
            if self.tested > MAX_BRANCHES {
                return Err(format!("试算超过 {MAX_BRANCHES} 次，请减少行动或规划深度"));
            }
            let action = &self.event.options[index];
            let changes = match self.attempt(t, index) {
                Ok(changes) => changes,
                Err(why) => {
                    if root {
                        self.notes.push(format!("放弃「{}」· {why}", action.name))
                    }
                    continue;
                }
            };
            // 在推演副本里等到抵达才能再行动。真实行程仍由日历调度。
            let arrival = changes
                .iter()
                .find_map(|c| match c.after {
                    Value::Traveling(_, _, due) => Some(due),
                    _ => None,
                })
                .unwrap_or(t);
            if arrival > last {
                if root {
                    self.notes
                        .push(format!("放弃「{}」· 在本次行动期限内无法抵达", action.name));
                }
                continue;
            }
            let mut candidate = self.project(t, arrival, depth, changes)?;
            candidate.score -= i128::from(action.cost);
            candidate.path.insert(0, index);
            if root {
                self.notes.push(format!(
                    "先做「{}」最高净分 {}，本步成本 {}",
                    action.name, candidate.score, action.cost
                ));
            }
            if candidate.score > best.score
                || (candidate.score == best.score && candidate.path.len() < best.path.len())
            {
                best = candidate
            }
        }
        Ok(best)
    }
}
