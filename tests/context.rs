use storyworld_core::{Book, Context, Options, review_serial};

const CANAL: &str = "世界 运河
人物 栾
人物 沈
人物 童 待登场
属性 童 年龄 7
关系 栾 童 信任 1
性格 栾 急躁 2
取得 铜片 栾
得知 栾 旧道
事件 1 风声 秘密撤走
真相 去向 西城
听说 栾 去向 北门
转述 栾 沈 去向 2
叙述 30 全知 西城夜里关门。
揭示 去向
事件 2 交还
移交 铜片 栾 沈
叙述 10 栾 都说他去了北门。
揭示 去向
引用 旧道
事件 4 改道
查证 栾 去向
忘记 栾 旧道
登场 童
叙述 20 栾 路条上盖着西城的印。
揭示 去向";

fn card(args: &str) -> String {
    let b = Book::parse(CANAL).unwrap();
    let run = b.run(&Options::default());
    assert!(run.ok(), "{:?}", run.issues);
    b.context(&run, &Context::parse(args.split_whitespace()).unwrap())
        .unwrap()
}

#[test]
fn authors_and_people_see_different_evidence() {
    let author = card("--at 风声");
    assert!(author.contains("待到@3") && author.contains("西城"));
    assert!(!author.contains("童"));
    let actor = card("--at 风声 --view 栾");
    assert!(actor.contains("听闻 · 北门"));
    for s in ["西城", "秘密撤走", "待到", "童", "沈"] {
        assert!(!actor.contains(s), "{s}")
    }
    assert!(!card("--view 沈 --at 交还").contains("北门"));
    assert!(card("--view 沈").contains("听闻 · 北门"));
    assert!(!card("--view 栾").contains("旧道"));
}

#[test]
fn delta_reports_losses_and_newly_visible_initial_values() {
    let handoff = card("--view 栾 --since 风声 --at 交还");
    assert!(handoff.contains("不再持有 铜片"));
    assert!(!handoff.contains("沈") && !handoff.contains("旧道"));
    let after = card("--view 栾 --since 交还");
    assert!(after.contains("查实 · 西城") && after.contains("记忆已失效"));
    assert!(!after.contains("旧道") && !after.contains("北门"));
    assert!(after.contains("信任=1"));
    assert!(card("--view 童 --since 交还").contains("年龄=7"));
    assert!(card("--since 交还").contains("已到@3"));
    assert_eq!(card("--since 改道").lines().count(), 1);
}

#[test]
fn an_item_can_change_hands_twice_after_the_last_query() {
    let book=Book::parse("世界 失物\n人物 甲\n人物 乙\n人物 丙\n取得 手帕 甲\n事件 1 初见\n事件 2 借用\n移交 手帕 甲 乙\n事件 3 转借\n移交 手帕 乙 丙").unwrap();
    let run = book.run(&Options::default());
    assert!(run.ok());
    let actor = |view| {
        book.context(
            &run,
            &Context {
                since: Some("初见"),
                view: Some(view),
                ..Default::default()
            },
        )
        .unwrap()
    };
    assert_eq!(actor("甲"), "甲@3 增量\n不再持有 手帕");
    assert!(!actor("乙").contains("丙"));
    assert!(actor("丙").contains("手帕"));
    assert!(card("--since 交还").contains("旧道=已忘记"));
}

#[test]
fn reader_uses_publication_order_and_does_not_see_later_corrections() {
    let early = card("--view 读者 --read-to 10");
    assert!(early.contains("北门") && !early.contains("西城"));
    let next = card("--view 读者 --read-to 20 --since 10");
    assert!(next.contains("路条") && !next.contains("北门") && !next.contains("夜里关门"));
    assert_eq!(card("--view 读者 --read-to 0"), "读者@0");
}

#[test]
fn filters_and_budgets_never_cut_inside_a_fact() {
    let focused = card("--focus 急躁 --focus 年龄");
    assert!(focused.contains("年龄=7") && focused.contains("急躁=2"));
    assert!(!focused.contains("北门") && !focused.contains("西城"));
    let full = card("--limit 4096");
    for n in 32..440 {
        let brief = card(&format!("--limit {n}"));
        assert!(brief.chars().count() <= n);
        assert!(
            brief
                .lines()
                .all(|l| l.starts_with('…') || full.lines().any(|f| f == l))
        );
    }
    assert!(card("--limit 32").contains("省略"));
}

#[test]
fn ambiguous_points_fail_explicitly() {
    let b = Book::parse(CANAL).unwrap();
    let run = b.run(&Options::default());
    for args in [
        "--view 童 --at 风声",
        "--read-to 3",
        "--view 读者 --at 风声",
        "--since 改道 --at 交还",
        "--at 不存在",
        "--limit 31",
        "--view 读者 --read-to 10 --since 20",
    ] {
        assert!(
            b.context(&run, &Context::parse(args.split_whitespace()).unwrap())
                .is_err(),
            "{args}"
        );
    }
    assert!(Context::parse(["--view"].into_iter()).is_err());
    assert!(Context::parse(["--limit", "-1"].into_iter()).is_err());
}

#[test]
fn serial_work_permits_a_thread_but_keeps_required_endings() {
    let b = Book::parse("世界 未完\n事件 1 借书\n伏笔 书签").unwrap();
    assert!(!b.run(&Options::default()).ok());
    let r = b.run_serial(&Options::default());
    assert!(
        b.context(&r, &Context::default())
            .unwrap()
            .contains("书签=待回收")
    );
    let unfinished = Book::parse(
        "世界 未完\n资源 钱 0\n结局 归还\n事件 1 借书\n反应 归还\n需要 借书\n当 资源 钱 >= 1",
    )
    .unwrap();
    assert!(!unfinished.run_serial(&Options::default()).ok())
}

#[test]
fn implicit_narration_reuses_only_the_line_attached_to_this_fence() {
    let start = "世界 海岸\n人物 许\n事件 1 到站";
    let fragment = "## 第二幕\n\n许：「雨停了。」\n\n```世界\n事件 2 见面\n叙述 1 许\n```";
    let merged = review_serial(start, fragment, None).unwrap();
    let run = Book::parse(&merged.source)
        .unwrap()
        .run(&Options::default());
    assert_eq!(run.reading_order()[0].text, "许：「雨停了。」");
    assert!(review_serial(start, "事件 2 见面\n叙述 1 许", None).is_err());
    assert!(review_serial(&merged.source, "```世界\n事件 3 别离\n叙述 2 许\n```", None).is_err());
}
