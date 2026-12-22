use storyworld_core::{Audit, Book, Key, Options, Run, Value, review_chapter};

const TIDE: &str = include_str!("../示例/潮钟.md");

fn event<'a>(run: &'a Run, id: &str) -> &'a storyworld_core::Record {
    run.records.iter().find(|r| r.id == id).unwrap()
}

fn value(run: &Run, key: Key) -> &Value {
    &run.state[&key]
}

#[test]
fn one_record_changes_a_family_and_a_market_but_not_the_past() {
    let book = Book::parse(TIDE).unwrap();
    let normal = book.run(&Options::default());
    let branch = book.run(&Options {
        omit: ["留底".into()].into(),
        until: None,
    });
    for (run, school, pop, price, gap, funds) in [
        (&normal, "拜师学船", 13, 3, 0, 24),
        (&branch, "义仓识字", 10, 5, 4, 40),
    ] {
        assert!(run.ok(), "{:?}", run.issues);
        assert_eq!(event(run, "入学").choice.as_deref(), Some(school));
        assert_eq!(
            value(run, Key::Population("盐埠".into())),
            &Value::Number(pop)
        );
        assert_eq!(value(run, Key::Funds("盐埠".into())), &Value::Number(funds));
        assert_eq!(
            value(run, Key::Price("盐埠".into(), "米".into())),
            &Value::Number(price)
        );
        assert_eq!(
            value(run, Key::Shortfall("盐埠".into(), "米".into())),
            &Value::Number(gap)
        );
        assert_eq!(
            value(run, Key::Truth("开闸缘由".into())),
            &Value::Label("放出载着孩子的渡船".into())
        );
        assert_eq!(
            value(run, Key::Attribute("小沚".into(), "年龄".into())),
            &Value::Number(6)
        );
        assert_eq!(run.reading_order().last().unwrap().order, 60);
    }
    assert_eq!(event(&normal, "迎汛").route, ["搭棚", "开炉"]);
    assert_eq!(event(&branch, "迎汛").route, ["张帆"]);
    assert_eq!(
        event(&branch, "@周期/迎汛/21").choice.as_deref(),
        Some("暂缓")
    );
    assert!(normal.causes("入学").iter().any(|r| r.id == "留底"));
    assert!(!branch.records.iter().any(|r| r.id == "对印"));
    assert_eq!(book.run(&Options::default()), normal);
    assert_eq!(Audit::new(book).unwrap().check("留底").category, "后续改变");
}

#[test]
fn an_interruption_changes_the_next_decision_only() {
    let chapter = review_chapter(TIDE, "事件 20 失铜\n改变 资源 炉铜 -2", Some("迎汛")).unwrap();
    assert!(chapter.summary.contains("张帆"));
    let run = Book::parse(&chapter.source)
        .unwrap()
        .run(&Options::default());
    assert_eq!(event(&run, "迎汛").route, ["搭棚", "开炉"]);
    let revised = event(&run, "@周期/迎汛/21");
    assert_eq!(revised.route, ["张帆"]);
    assert!(revised.parents.contains("失铜"));
    assert!(revised.reasons.iter().any(|s| s.contains("炉铜")));
    assert_eq!(value(&run, Key::Resource("炉铜".into())), &Value::Number(0));
    assert_eq!(value(&run, Key::Resource("风帆".into())), &Value::Number(0));
    assert_eq!(event(&run, "入学").choice.as_deref(), Some("义仓识字"));
}

const WALK: &str = "世界 行路
地点 村
地点 城
人物 丁 村
路线 村 城 3
状态 店面 未开
自主 1 1 4 开业 丁 2
目标 开店 10 状态 店面 已开
行动 赶路 2
出发 丁 城
行动 开张 1
在 城 丁
设置 店面 已开";

#[test]
fn planning_uses_travel_time_without_actually_moving_twice() {
    let run = Book::parse(WALK).unwrap().run(&Options::default());
    assert!(run.ok(), "{:?}", run.issues);
    assert_eq!(event(&run, "开业").route, ["赶路", "开张"]);
    assert_eq!(event(&run, "@周期/开业/2").choice.as_deref(), Some("暂缓"));
    assert_eq!(event(&run, "@周期/开业/4").choice.as_deref(), Some("开张"));
    assert_eq!(run.records.iter().filter(|r| r.kind == "到期").count(), 1);
    for text in [WALK.replace("1 1 4", "1 1 3"), WALK.replace("丁 2", "丁 1")] {
        let r = Book::parse(&text).unwrap().run(&Options::default());
        assert!(r.ok());
        assert_eq!(value(&r, Key::Person("丁".into())), &Value::At("村".into()));
        assert!(r.records.iter().all(|r| r.route.is_empty()));
    }
}

#[test]
fn private_thoughts_and_secret_facts_are_not_planning_inputs() {
    let src = "世界 边界
人物 甲
人物 乙
属性 乙 体力 1
性格 乙 勇气 1
状态 去向 未定
自主 1 1 2 问 甲 2
目标 出行 3 状态 去向 走
行动 走 1
当 条件
设置 去向 走";
    for check in [
        "真相 谜题 答案",
        "认定 乙 谜题 答案",
        "查实 乙 谜题 答案",
        "属性 乙 体力 >= 1",
        "性格 乙 勇气 > 0",
        "持有 钱 乙",
        "知情 乙 答案",
        "伏笔 字条",
    ] {
        assert!(Book::parse(&src.replace("条件", check)).is_err(), "{check}");
    }
    assert!(Book::parse(&src.replace("当 条件", "改变 属性 乙 体力 -1")).is_err());
    assert!(Book::parse(&src.replace("当 条件", "当 认定 甲 谜题 答案")).is_ok());
    assert!(Book::parse(&WALK.replace("丁 2", "丁 7")).is_err());
}

#[test]
fn negative_preferences_and_ties_have_predictable_effects() {
    let src = "世界 选择
人物 甲
性格 甲 畏水 2
状态 去向 未定
自主 2 1 2 出门 甲 1
目标 过河 10 状态 去向 对岸
偏好 -9 性格 甲 畏水 >= 2
行动 游泳 1
设置 去向 对岸
行动 乘船 1
设置 去向 对岸";
    let decide = |s: &str| {
        Book::parse(s).unwrap().run(&Options::default()).records[0]
            .choice
            .clone()
            .unwrap()
    };
    assert_eq!(decide(src), "暂缓");
    assert_eq!(decide(&src.replace("畏水 2", "畏水 1")), "游泳");
    assert_eq!(
        decide(&src.replace("-9", "-3").replace("游泳 1", "游泳 3")),
        "乘船"
    );
}

#[test]
fn removing_a_whole_cycle_does_not_count_each_tick_as_a_separate_consequence() {
    let source = "世界 树\n资源 年轮 0\n周期 1 1 4 长高\n改变 资源 年轮 1";
    let audit = Audit::new(Book::parse(source).unwrap()).unwrap();
    assert_eq!(audit.check("长高").category, "仅终态改变");
    assert_eq!(audit.check("无此事").category, "发生冲突");
}

#[test]
fn projected_steps_recheck_shared_conditions() {
    let restricted = WALK.replace("目标 开店", "在 村 丁\n目标 开店");
    let run = Book::parse(&restricted).unwrap().run(&Options::default());
    assert!(run.ok());
    assert_eq!(event(&run, "开业").choice.as_deref(), Some("暂缓"));
    assert_eq!(
        value(&run, Key::Person("丁".into())),
        &Value::At("村".into())
    );
}

#[test]
fn personal_planning_is_inactive_outside_a_lifetime() {
    let source = "世界 春秋
人物 母
人物 女 待登场
状态 去向 未定
事件 2 初见
出生 女 - 母
事件 5 病逝
离世 女
自主 1 1 8 看花 女 1
目标 赏春 3 状态 去向 花园
行动 走 1
设置 去向 花园";
    let run = Book::parse(source).unwrap().run(&Options::default());
    assert!(run.ok(), "{:?}", run.issues);
    assert_eq!(
        run.records
            .iter()
            .filter(|r| r.kind == "自主")
            .map(|r| r.time)
            .collect::<Vec<_>>(),
        [2, 3, 4]
    );
}
