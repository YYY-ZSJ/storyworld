use super::*;
use crate::rules::Pending;

#[derive(Default)]
struct Moment {
    events: Vec<usize>,
    arrivals: Vec<Event>,
    wake: BTreeSet<usize>,
}

pub(super) struct Engine<'a> {
    pub book: &'a Book,
    pub run: Run,
    pub source: BTreeMap<Key, String>,
    done: BTreeMap<String, usize>,
    calendar: BTreeMap<Tick, Moment>,
    alarms: BTreeMap<&'a str, Vec<(Tick, usize)>>,
    watch: BTreeMap<Key, Vec<usize>>,
    ready: BTreeSet<usize>,
    pub(super) plans_tested: usize,
}

impl Book {
    pub fn run(&self, options: &Options) -> Run {
        self.run_with_endings(options, true)
    }

    /// 连载仍检查已声明的结局和阅读顺序，允许伏笔留到后文。
    pub fn run_serial(&self, options: &Options) -> Run {
        self.run_with_endings(options, false)
    }

    pub(super) fn run_with_endings(&self, options: &Options, require_payoffs: bool) -> Run {
        let mut engine = Engine::new(self, self.initial.clone());
        if let Err(reason) = engine.replay(options) {
            engine.run.issues.push(reason)
        } else if options.until.is_none() {
            engine.check_endings(require_payoffs);
        }
        engine.run
    }
}

impl<'a> Engine<'a> {
    pub(super) fn new(book: &'a Book, state: BTreeMap<Key, Value>) -> Self {
        Self {
            book,
            run: Run {
                state,
                ..Run::default()
            },
            source: BTreeMap::new(),
            done: BTreeMap::new(),
            calendar: BTreeMap::new(),
            watch: BTreeMap::new(),
            ready: BTreeSet::new(),
            plans_tested: 0,
            alarms: BTreeMap::new(),
        }
    }

    pub fn past(&self, id: &str) -> Result<&Record> {
        let index = self
            .done
            .get(id)
            .ok_or_else(|| format!("缺少前因「{id}」"))?;
        Ok(&self.run.records[*index])
    }

    fn choose<'b>(&self, event: &'b Event, tx: &mut Pending) -> Result<&'b Block> {
        let mut selected = None;
        for option in &event.options {
            let people = tx.record.people.clone();
            let places = tx.record.locations.clone();
            let reasons = tx.record.reasons.len();
            match option
                .body
                .conditions
                .iter()
                .try_for_each(|c| tx.check(self, c))
            {
                Err(why) => {
                    // 未采用方案的判断可影响选择，但其中的人物不因此到场。
                    tx.record.people = people;
                    tx.record.locations = places;
                    tx.record.reasons.truncate(reasons);
                    tx.record
                        .reasons
                        .push(format!("放弃「{}」· {why}", option.name));
                }
                Ok(()) => {
                    tx.record.choice = Some(option.name.clone());
                    selected = Some(&option.body);
                    break;
                }
            }
        }
        selected.ok_or_else(|| format!("没有可选的行动，{}", tx.record.reasons.join("，")))
    }

    fn prepare(
        &mut self,
        event: &Event,
        time: Tick,
        kind: &'static str,
    ) -> Result<Option<Pending>> {
        let mut tx = Pending::new(event, time, kind);
        for check in &event.body.conditions {
            if let Err(reason) = tx.check(self, check) {
                if event.time.is_none() {
                    self.run.dormant.insert(event.id.clone(), reason);
                    return Ok(None);
                }
                if event.cycle.is_some() {
                    return Ok(None);
                }
                return Err(reason);
            }
        }
        let block = if let Some(person) = &event.actor {
            if let Err(why) = tx.check(self, &Condition::Active(vec![person.clone()])) {
                if event.agenda.is_some() {
                    return Ok(None);
                }
                return Err(why);
            }
            let common = tx.record.parents.clone();
            let chosen = if let Some(agenda) = &event.agenda {
                agenda.decide(self, event, &mut tx)?
            } else {
                self.choose(event, &mut tx)?
            };
            for id in tx.record.parents.difference(&common) {
                tx.record.relations.insert(id.clone(), Relation::Decision);
            }
            chosen
        } else {
            &event.body
        };
        for effect in &block.effects {
            tx.apply(self, effect)?;
        }
        if let Some(scene) = block.narration.as_ref().or(event.body.narration.as_ref()) {
            tx.narrate(self, scene)?;
        }
        let changes = &tx.record.changes;
        if changes.iter().any(|c| c.after == Value::Paid)
            && changes.iter().all(|c| matches!(c.key, Key::Thread(_)))
            && tx.timers.is_empty()
        {
            return Err("空回收，须同时改变人物、物品或世界，或真正发出消息".into());
        }
        Ok(Some(tx))
    }

    // 先验证整件事，所有写入及定时任务一起提交。失败时保留上一刻的世界。
    fn fire(&mut self, event: &Event, time: Tick, kind: &'static str) -> Result<bool> {
        let Some(tx) = self
            .prepare(event, time, kind)
            .map_err(|why| format!("时刻 {time} · {} {} · {why}", event.id, event.text))?
        else {
            return Ok(false);
        };
        if let Some(waits) = self.alarms.get(event.id.as_str()) {
            for &(dt, i) in waits {
                if dt == 0 {
                    self.ready.insert(i);
                } else {
                    self.calendar
                        .entry(time.checked_add(dt).ok_or("等待时刻溢出")?)
                        .or_default()
                        .wake
                        .insert(i);
                }
            }
        }
        for delivery in tx.timers {
            let t = delivery.time.expect("自动交付有明确到期时间");
            self.calendar.entry(t).or_default().arrivals.push(delivery);
        }
        for c in &tx.record.changes {
            if let Some(indices) = self.watch.get(&c.key) {
                self.ready.extend(indices)
            }
            self.run.state.insert(c.key.clone(), c.after.clone());
            self.source.insert(c.key.clone(), event.id.clone());
        }
        if event.time.is_none() {
            self.run.dormant.remove(&event.id);
        }
        self.done.insert(event.id.clone(), self.run.records.len());
        self.run.records.push(tx.record);
        Ok(true)
    }

    // 每个反应至多触发一次，按声明顺序解决同时满足的条件。
    fn settle(&mut self, t: Tick) -> Result<()> {
        while let Some(i) = self.ready.pop_first() {
            let event = &self.book.entries[i];
            if !self.done.contains_key(&event.id) {
                self.fire(event, t, "反应")?;
            }
        }
        Ok(())
    }

    fn scheduled(&mut self, index: usize, t: Tick) -> Result<()> {
        let e = &self.book.entries[index];
        if let Some((step, end)) = e.cycle {
            let mut occurrence = e.clone();
            if e.time != Some(t) {
                occurrence.id = format!("@周期/{}/{t}", e.id)
            }
            self.fire(
                &occurrence,
                t,
                if e.agenda.is_some() {
                    "自主"
                } else {
                    "周期"
                },
            )?;
            if let Some(next) = t.checked_add(step).filter(|&n| n <= end) {
                self.calendar.entry(next).or_default().events.push(index)
            }
        } else {
            self.fire(
                e,
                t,
                if e.actor.is_some() {
                    "抉择"
                } else {
                    "事件"
                },
            )?;
        }
        Ok(())
    }

    fn prepare_calendar(&mut self, opts: &Options) -> Result<()> {
        for id in &opts.omit {
            if !self.book.entries.iter().any(|e| &e.id == id) {
                return Err(format!("没有可跳过的事件「{id}」"));
            }
        }
        self.calendar.entry(0).or_default();
        for (i, e) in self.book.entries.iter().enumerate() {
            if opts.omit.contains(&e.id) {
                continue;
            }
            if let Some(t) = e.time {
                self.calendar.entry(t).or_default().events.push(i);
            } else {
                self.ready.insert(i);
                for c in &e.body.conditions {
                    match c {
                        Condition::After(id, dt) => {
                            self.alarms.entry(id).or_default().push((*dt, i))
                        }
                        Condition::Choice(id, _) => self.alarms.entry(id).or_default().push((0, i)),
                        Condition::Is(k, _)
                        | Condition::RoadOpen(k, _)
                        | Condition::Number(k, _, _) => {
                            for a in k.owners() {
                                let key = Key::Person(a.clone());
                                if self.book.initial.get(&key) == Some(&Value::Absent) {
                                    self.watch.entry(key).or_default().push(i);
                                }
                            }
                            self.watch.entry(k.clone()).or_default().push(i)
                        }
                        Condition::Believes(a, k, _) => self
                            .watch
                            .entry(Key::Opinion(a.clone(), k.clone()))
                            .or_default()
                            .push(i),
                        Condition::Present(_, names)
                        | Condition::Together(names)
                        | Condition::Active(names) => {
                            for a in names {
                                self.watch
                                    .entry(Key::Person(a.clone()))
                                    .or_default()
                                    .push(i);
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn replay(&mut self, opts: &Options) -> Result<()> {
        self.prepare_calendar(opts)?;
        // 限制输入文件触发的周期展开量，避免超长周期耗尽离线页面内存。
        const MAX_OCCURRENCES: usize = 100_000;
        let mut occurrences = 0;
        while let Some((t, moment)) = self.calendar.pop_first() {
            if opts.until.is_some_and(|max| t > max) {
                break;
            }
            self.ready.extend(moment.wake);
            for job in moment.arrivals {
                self.fire(&job, t, "到期")?;
            }
            self.settle(t)?;
            let mut events = moment.events;
            events.sort_unstable();
            for i in events {
                if self.book.entries[i].cycle.is_some() {
                    occurrences += 1;
                    if occurrences > MAX_OCCURRENCES {
                        return Err(format!("超过 {MAX_OCCURRENCES} 次周期，请缩短试演区间"));
                    }
                }
                self.scheduled(i, t)?;
                self.settle(t)?;
            }
        }
        Ok(())
    }

    fn check_endings(&mut self, require_payoffs: bool) {
        if let Err(reason) = self.run.check_reading() {
            self.run.issues.push(reason)
        }
        if require_payoffs {
            for (k, v) in &self.run.state {
                if *v == Value::Planted {
                    self.run
                        .issues
                        .push(format!("{k} 未回收，埋于 {}", self.source[k]))
                }
            }
        }
        for id in &self.book.endings {
            if !self.done.contains_key(id) {
                self.run.issues.push(format!("结局缺少「{id}」"))
            }
        }
    }
}
