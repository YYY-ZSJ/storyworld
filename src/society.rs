use super::*;
use crate::{rules::Pending, run::Engine};

// 只在作品显式安排的结市时刻结算。短缺留给当地政策和人物反应处理。
impl Pending {
    pub(super) fn market(
        &mut self,
        e: &Engine,
        town: &str,
        good: &str,
        share: i64,
        step: i64,
    ) -> Result<()> {
        self.record.locations.insert(town.into());
        let population = self.number(e, &Key::Population(town.into()))?;
        let demand = population.checked_mul(share).ok_or("市场需求溢出")?;
        let stock = Key::Stock(town.into(), good.into());
        let price = Key::Price(town.into(), good.into());
        let gap = Key::Shortfall(town.into(), good.into());
        let have = self.number(e, &stock)?;
        let old_price = self.number(e, &price)?;
        let new_price = match have.cmp(&demand) {
            std::cmp::Ordering::Less => old_price.checked_add(step).ok_or("价格溢出")?,
            std::cmp::Ordering::Equal => old_price,
            std::cmp::Ordering::Greater => 1.max(old_price - step),
        };
        let shortage = (demand - have).max(0);
        self.record.reasons.push(format!(
            "{town} 的 {good} 需求 {population} × {share} = {demand}，供应 {have}，缺口 {shortage}"
        ));
        for (key, n) in [
            (stock, (have - demand).max(0)),
            (gap, shortage),
            (price, new_price),
        ] {
            if self.number(e, &key)? != n {
                self.put(e, key, Value::Number(n))?;
            }
        }
        Ok(())
    }

    pub(super) fn road_state(&mut self, e: &Engine, key: &Key) -> Result<(Tick, bool)> {
        match self.read(e, key) {
            Some(Value::Road { duration, open }) => Ok((duration, open)),
            _ => match key {
                Key::Road(a, b) => Err(format!("没有从{a}到{b}的路线")),
                _ => Err(format!("{key} 不是路线")),
            },
        }
    }

    // 只在启程时检查路线。封路前已经上路的人和货沿用原到达时刻。
    pub(super) fn route(&mut self, e: &Engine, from: &str, to: &str) -> Result<Tick> {
        self.record.locations.insert(from.into());
        let (duration, open) = self.road_state(e, &Key::Road(from.into(), to.into()))?;
        if !open {
            return Err(format!("从{from}到{to}的路线已封闭"));
        }
        Ok(duration)
    }

    pub(super) fn trade(
        &mut self,
        e: &Engine,
        from: &str,
        to: &str,
        good: &str,
        qty: i64,
    ) -> Result<()> {
        let delay = self.route(e, from, to)?;
        let price = self.number(e, &Key::Price(from.into(), good.into()))?;
        let cost = price.checked_mul(qty).ok_or("货款溢出")?;
        self.add(e, &Key::Funds(to.into()), -cost)?;
        self.add(e, &Key::Funds(from.into()), cost)?;
        self.add(e, &Key::Stock(from.into(), good.into()), -qty)?;
        let due = self.schedule(
            delay,
            format!("{to} 收到 {from} 运来的 {good} {qty}"),
            Effect::Add(Key::Stock(to.into(), good.into()), qty),
        )?;
        self.record.reasons.push(format!(
            "{from} 售给 {to} 的 {good}，{qty} × {price} = {cost}，时刻 {due} 到货"
        ));
        Ok(())
    }

    pub(super) fn migrate(&mut self, e: &Engine, from: &str, to: &str, qty: i64) -> Result<()> {
        let delay = self.route(e, from, to)?;
        self.add(e, &Key::Population(from.into()), -qty)?;
        self.schedule(
            delay,
            format!("{qty} 人从 {from} 迁至 {to}"),
            Effect::Add(Key::Population(to.into()), qty),
        )?;
        Ok(())
    }

    pub(super) fn spread(&mut self, e: &Engine, from: &str, to: &str, tech: &str) -> Result<()> {
        let delay = self.route(e, from, to)?;
        self.check(
            e,
            &Condition::Is(Key::Technology(from.into(), tech.into()), Value::Known),
        )?;
        self.schedule(
            delay,
            format!("{to} 从 {from} 引进「{tech}」"),
            Effect::Write(Key::Technology(to.into(), tech.into()), Value::Known),
        )?;
        Ok(())
    }
}
