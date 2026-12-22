use storyworld_core::{Book, Options, Value, review_chapter, review_serial};

const ACCOUNT: &str = "世界 渡船
人物 甲
人物 乙
人物 丙 待登场
得知 甲 私印
资源 钱 1
事件 1 起火 暗中救人
真相 起火 避险
叙述 30 全知 老人点火是为了示警。
揭示 起火
照应 10 起火
事件 2 误听
听说 甲 起火 纵火
转述 甲 乙 起火 2
叙述 10 甲 他们说是他放的火。
揭示 起火
引用 私印
事件 3 查证
查证 甲 起火
叙述 20 甲 翻到第二页，原来还有人活着。
揭示 起火
照应 10 私印
反应 靠岸
当 认定 乙 起火 纵火
改变 资源 钱 -1";

#[test]
fn delivery_freezes_the_rumor_when_sent_not_when_read() {
    let book = Book::parse(ACCOUNT).unwrap();
    let run = book.run(&Options::default());
    assert!(run.ok(), "{:?}", run.issues);
    assert_eq!(run.records.last().unwrap().time, 4);
    assert!(run.records.last().unwrap().parents.contains("@误听/1"));
    let pages = run.reading_order();
    assert_eq!(pages[0].reveals[0].1, Value::Reported("纵火".into()));
    assert_eq!(pages[1].reveals[0].1, Value::Witnessed("避险".into()));
    assert_eq!(pages[2].reveals[0].1, Value::Label("避险".into()));
    let pending = book.brief(&run, Some("查证"), "乙", None).unwrap();
    assert!(!pending.contains("纵火"));
    let received = book.brief(&run, None, "乙", None).unwrap();
    assert!(received.contains("听闻 · 纵火"));
    assert!(!received.contains("避险"));
    let blocked = Book::parse(&format!("{ACCOUNT}\n事件 5 听信\n听说 甲 起火 短路")).unwrap();
    assert!(!blocked.run(&Options::default()).ok());
}

#[test]
fn perspective_blocks_future_and_private_information() {
    let book = Book::parse(ACCOUNT).unwrap();
    let run = book.run(&Options::default());
    let card = book.brief(&run, Some("误听"), "甲", None).unwrap();
    for secret in ["避险", "暗中救人", "还有人活着", "乙", "丙"] {
        assert!(!card.contains(secret), "{secret}")
    }
    assert!(card.contains("他们说是他放的火"));
    let human = book.brief(&run, None, "读者", Some(10)).unwrap();
    assert!(human.contains("听闻 · 纵火"));
    assert!(!human.contains("避险"));
    assert!(!human.contains("老人点火"));
    let overview = book.brief(&run, Some("误听"), "作者", None).unwrap();
    assert!(overview.contains("避险"));
    assert!(overview.contains("时刻 4"));
    assert!(!overview.contains("查实 · 避险"));
    assert!(book.brief(&run, Some("误听"), "读者", None).is_err());
    assert!(book.brief(&run, None, "乙", Some(1)).is_err());
    assert!(book.brief(&run, None, "丙", None).is_err());
    assert!(book.brief(&run, Some("不存在"), "作者", None).is_err());
}

#[test]
fn callbacks_validate_reader_order_independently_of_world_order() {
    let book = Book::parse(ACCOUNT).unwrap();
    assert!(
        book.run(&Options {
            until: Some(1),
            ..Default::default()
        })
        .ok()
    );
    let skip = book.run(&Options {
        omit: ["误听".into()].into(),
        until: None,
    });
    assert!(!skip.ok());
    assert!(skip.issues.join("").contains("照应"));
    for text in [
        ACCOUNT.replace("照应 10 私印", "照应 10 缺失"),
        ACCOUNT.replace("引用 私印", "引用 不知道"),
        ACCOUNT.replace("叙述 10 甲", "叙述 10 乙"),
    ] {
        let r = Book::parse(&text).unwrap().run(&Options::default());
        assert!(!r.ok());
    }
    assert!(Book::parse(&ACCOUNT.replace("叙述 20", "叙述 10")).is_err());
    assert!(Book::parse(&ACCOUNT.replace("照应 10 私印", "照应 30 起火")).is_err());
    assert!(review_serial(ACCOUNT, "事件 6 继续\n叙述 40 甲 后来\n照应 15", None).is_err());
}

#[test]
fn a_chapter_isolated_from_the_previous_block_cannot_rewrite_history() {
    let new_page = "## 夜班\n\n故事。\n\n\x60\x60\x60世界\n事件 5 新\n得知 乙 试写\n\x60\x60\x60";
    let combined = review_chapter(ACCOUNT, new_page, None).unwrap();
    assert_eq!(combined.first_event, "新");
    assert!(combined.source.contains("故事。"));
    let next = review_chapter(&combined.source, "事件 6 后续\n当 知情 乙 试写", None).unwrap();
    assert!(
        Book::parse(&next.source)
            .unwrap()
            .run(&Options::default())
            .ok()
    );
    for fragment in [
        "改变 资源 钱 -1\n事件 6 接",
        "只有正文",
        "事件 1 提前",
        "事件 5 起火",
        "事件 6 读取\n当 知情 乙 私印",
        "反应 空\n当 知情 乙 私印",
    ] {
        assert!(
            review_chapter(ACCOUNT, fragment, None).is_err(),
            "{fragment}"
        );
    }
    assert!(review_chapter(ACCOUNT, "事件 1 插叙", Some("起火")).is_ok());
}

#[test]
fn unfinished_threads_are_for_serial_drafts_only() {
    let add = "事件 6 开封\n伏笔 旧信";
    assert!(review_chapter(ACCOUNT, add, None).is_err());
    let draft = review_serial(ACCOUNT, add, None).unwrap();
    assert!(draft.summary.contains("旧信"));
    assert!(review_serial(ACCOUNT, "事件 6 结尾\n结局 不存在", None).is_err());
    let done = review_chapter(&draft.source, "事件 7 对印\n回收 旧信\n得知 乙 落款", None).unwrap();
    assert!(
        Book::parse(&done.source)
            .unwrap()
            .run(&Options::default())
            .ok()
    );
    let old = "世界 心愿\n状态 路 开\n事件 1 埋\n伏笔 印\n事件 3 查\n反应 还\n需要 查\n当 状态 路 开\n回收 印\n设置 路 禁";
    assert!(review_serial(old, "事件 2 改期\n设置 路 断", Some("埋")).is_err());
}

#[test]
fn forgetting_hides_old_quotes_but_does_not_erase_the_reader_page() {
    let old = "世界 旧事\n人物 甲\n人物 乙\n得知 乙 红绳\n事件 1 记住\n得知 甲 红绳\n叙述 1 甲 红绳系在左手。\n引用 红绳\n事件 3 淡忘\n忘记 甲 红绳";
    let book = Book::parse(old).unwrap();
    let run = book.run(&Options::default());
    assert!(run.ok());
    assert!(!book.brief(&run, None, "甲", None).unwrap().contains("红绳"));
    assert!(
        book.brief(&run, None, "读者", None)
            .unwrap()
            .contains("红绳")
    );
    assert!(review_chapter(old, "事件 4 记起\n当 知情 甲 红绳", None).is_err());
    let refreshed = review_chapter(
        old,
        "事件 4 提醒\n告知 乙 甲 红绳\n事件 5 记起\n当 知情 甲 红绳",
        None,
    )
    .unwrap();
    let after = Book::parse(&refreshed.source)
        .unwrap()
        .run(&Options::default());
    assert!(after.causes("记起").iter().any(|r| r.id == "淡忘"));
}

#[test]
fn predeclared_abilities_are_not_visible_until_birth() {
    let s = "世界 初生\n人物 甲\n人物 乙 待登场\n属性 乙 音感 10\n关系 甲 乙 好感 1\n状态 天赋 未知\n反应 才能\n当 属性 乙 音感 >= 5\n设置 天赋 擅唱\n事件 3 降生\n出生 乙 - 甲";
    let book = Book::parse(s).unwrap();
    let run = book.run(&Options::default());
    assert!(run.ok());
    assert_eq!(run.records[0].id, "降生");
    assert_eq!(run.records[1].time, 3);
    assert!(run.records[1].parents.contains("降生"));
    assert!(
        !book
            .brief(&run, Some(""), "甲", None)
            .unwrap()
            .contains("乙")
    );
    assert!(
        !book
            .brief(&run, Some(""), "作者", None)
            .unwrap()
            .contains("音感")
    );
}

#[test]
fn thread_ledger_lists_concrete_consequences_and_direct_references() {
    let sample = Book::parse(include_str!("../示例/潮钟.md")).unwrap();
    let early = sample.run(&Options {
        until: Some(2),
        ..Default::default()
    });
    assert_eq!(early.threads()[0].consequence(), "待回收");
    let run = sample.run(&Options::default());
    let traces = run.threads();
    let t = &traces[0];
    assert_eq!(t.setup.id, "旧洪");
    assert_eq!(t.payoff.unwrap().id, "开柜");
    assert!(t.consequence().contains("铜钥"));
    assert_eq!(
        t.next.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["回函", "对印"]
    );
}
