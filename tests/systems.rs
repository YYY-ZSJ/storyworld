use storyworld_core::{Book, Options, Run, Value};

fn replay(s: &str) -> Run {
    Book::parse(s).unwrap().run(&Options::default())
}
fn field(run: &Run, k: &str) -> String {
    run.state
        .iter()
        .find(|(key, _)| key.to_string() == k)
        .unwrap()
        .1
        .to_string()
}

const PORTS: &str = "世界 河湾
地点 源
地点 港
路线 源 港 2
市镇 源 8 3
市镇 港 2 20
货物 源 米 10 2
货物 港 米 1 1
技术 源 制陶
事件 1 开航
贸易 源 港 米 5
迁移 源 港 3
传播 源 港 制陶";

#[test]
fn shipments_people_and_skills_are_in_transit_until_arrival() {
    let text = format!(
        "{PORTS}\n事件 3 验收\n当 技术 港 制陶\n当 人口 港 = 5\n当 库存 港 米 = 6\n结市 港 米 1 3"
    );
    let book = Book::parse(&text).unwrap();
    let early = book.run(&Options {
        until: Some(2),
        ..Default::default()
    });
    assert!(early.ok());
    for (key, v) in [
        ("人口 源", "5"),
        ("人口 港", "2"),
        ("公款 源", "13"),
        ("公款 港", "10"),
        ("库存 源 米", "5"),
        ("库存 港 米", "1"),
    ] {
        assert_eq!(field(&early, key), v);
    }
    assert_eq!(early.records[0].deliveries.len(), 3);
    let info = book.brief(&early, None, "作者", None).unwrap();
    assert!(info.contains("时刻 3 · 港 从 源 引进"));
    let run = book.run(&Options::default());
    assert!(run.ok(), "{:?}", run.issues);
    assert_eq!(field(&run, "人口 港"), "5");
    assert_eq!(field(&run, "库存 港 米"), "1");
    assert_eq!(field(&run, "单价 港 米"), "1");
    assert!(run.causes("验收").iter().any(|r| r.id == "开航"));
}

#[test]
fn failed_bargain_rolls_back_all_payments_and_jobs() {
    for text in [
        PORTS.replace("米 10", "米 4"),
        PORTS.replace("2 20", "2 1"),
        PORTS.replace("港 3\n传播", "港 30\n传播"),
        PORTS.replace("路线 源 港", "路线 港 源"),
        PORTS.replace("米 10 2", "米 10 9223372036854775807"),
    ] {
        let run = replay(&text);
        assert!(!run.ok());
        assert!(run.records.is_empty());
        assert_eq!(field(&run, "公款 源"), "3");
        assert_eq!(field(&run, "库存 港 米"), "1");
    }
}

#[test]
fn shortfall_is_derived_and_cannot_be_forged() {
    let result = replay(&format!("{PORTS}\n事件 4 结账\n结市 港 米 2 1"));
    assert_eq!(field(&result, "缺口 港 米"), "4");
    assert_eq!(field(&result, "库存 港 米"), "0");
    assert_eq!(field(&result, "单价 港 米"), "2");
    assert_eq!(field(&result, "人口 港"), "5");
    assert!(Book::parse(&format!("{PORTS}\n改变 缺口 港 米 -1")).is_err());
    assert!(
        !replay(&format!(
            "{PORTS}\n事件 4 结账\n结市 港 米 9223372036854775807 1"
        ))
        .ok()
    );
}

const FAMILY: &str = "世界 瓦房
人物 宋
人物 唐
人物 明 待登场
人物 柳
属性 唐 识字 4
属性 明 识字 0
取得 书 唐
取得 屋 唐
事件 0 婚
成婚 宋 唐
事件 1 生
出生 明 - 宋 唐
事件 8 读
当 亲子 唐 明
传授 唐 明 识字 3
事件 10 丧
离世 唐
事件 11 立契
继承 书 唐 明
继承 屋 唐 宋";

#[test]
fn two_generations_receive_distinct_things() {
    let run = replay(FAMILY);
    assert!(run.ok(), "{:?}", run.issues);
    assert_eq!(field(&run, "属性 明 识字"), "3");
    assert_eq!(field(&run, "物品 书"), "明");
    assert_eq!(field(&run, "物品 屋"), "宋");
    assert!(run.state.values().any(|v| v == &Value::Bereaved));
    assert!(run.causes("立契").iter().any(|r| r.id == "婚"));
    assert!(!replay(&format!("{FAMILY}\n事件 12 再见\n参与 唐")).ok());
    assert!(!replay(&FAMILY.replace("继承 书 唐 明", "继承 书 唐 柳")).ok());
    assert!(!replay(&FAMILY.replace("离世 唐", "退场 唐")).ok());
    assert!(!replay(&FAMILY.replace("事件 10 丧", "事件 9 分\n离异 宋 唐\n事件 10 丧")).ok());
    assert!(!replay(&FAMILY.replace("识字 3", "识字 5")).ok());
    assert!(!replay(&FAMILY.replace("成婚 宋 唐", "成婚 宋 唐\n离世 唐")).ok());
}

#[test]
fn genealogy_and_birth_have_structural_guards() {
    let open = "世界 家\n人物 甲\n人物 乙\n人物 丙";
    for bad in [
        "亲子 甲 甲",
        "亲子 甲 乙\n亲子 乙 丙\n亲子 丙 甲",
        "婚姻 甲 乙\n婚姻 乙 甲",
    ] {
        assert!(Book::parse(&format!("{open}\n{bad}\n事件 0 看")).is_err());
    }
    assert!(Book::parse(&FAMILY.replace("明 - 宋 唐", "明 - 宋 宋")).is_err());
    assert!(
        !replay("世界 生\n地点 甲\n地点 乙\n人物 母 甲\n人物 女 待登场\n事件 0 产\n出生 女 乙 母")
            .ok()
    );
}

const POWER: &str = "世界 匣
人物 秦
人物 韩
资源 墨 3
属性 秦 气 6
属性 韩 气 10
资源 印 0
能力 制符 2 秦 韩
当 属性 本人 气 >= 3
消耗 属性 本人 气 3
消耗 资源 墨 1
改变 资源 印 1
结束
掌握 秦 制符
事件 1 试
施展 秦 制符";

#[test]
fn every_spell_has_its_own_caster_cooldown_and_cost() {
    let run = replay(&format!("{POWER}\n事件 2 再\n施展 秦 制符"));
    assert!(run.issues[0].contains("冷却"));
    assert_eq!(field(&run, "资源 印"), "1");
    let run = replay(&format!(
        "{POWER}\n事件 2 学\n掌握 韩 制符\n事件 2 刻\n施展 韩 制符\n事件 3 再\n施展 秦 制符"
    ));
    assert!(run.ok(), "{:?}", run.issues);
    assert_eq!(field(&run, "属性 韩 气"), "7");
    assert_eq!(field(&run, "属性 秦 气"), "0");
    assert_eq!(field(&run, "资源 墨"), "0");
    assert_eq!(field(&run, "资源 印"), "3");
    assert!(!replay(&POWER.replace("施展 秦", "施展 韩")).ok());
    let lack = replay(&POWER.replace("墨 3", "墨 0"));
    assert_eq!(field(&lack, "属性 秦 气"), "6");
    assert!(!lack.ok());
    assert!(!replay(&POWER.replace("事件 1", "事件 18446744073709551615")).ok());
}

#[test]
fn skill_definition_does_not_bypass_private_data_or_duplicate_costs() {
    for effect in [
        "改变 属性 韩 气 -1",
        "改变 属性 本人 气 1",
        "当 真相 密令 有",
        "消耗 资源 墨 2",
    ] {
        assert!(
            Book::parse(&POWER.replace("改变 资源 印 1", effect)).is_err(),
            "{effect}"
        );
    }
    assert!(Book::parse("世界 错误\n人物 宋\n能力 无价 0 宋\n结束\n事件 1 试").is_err());
}

#[test]
fn closing_a_road_blocks_new_departures_but_not_people_already_on_it() {
    let start = "世界 关卡\n地点 甲\n地点 乙\n路线 甲 乙 3\n人物 张 甲\n人物 吴 甲\n事件 0 抢先\n出发 张 乙\n事件 1 禁令\n封路 甲 乙";
    let closed = replay(&format!("{start}\n事件 2 赶路\n出发 吴 乙"));
    assert!(closed.issues[0].contains("封闭"));
    let end = replay(&format!(
        "{start}\n反应 解禁\n当 路况 甲 乙 封闭\n等待 禁令 3\n开路 甲 乙\n反应 赶路\n需要 禁令\n当 路况 甲 乙 通行\n出发 吴 乙"
    ));
    assert!(end.ok(), "{:?}", end.issues);
    assert_eq!(field(&end, "位置 张"), "乙");
    assert_eq!(field(&end, "位置 吴"), "乙");
    assert_eq!(end.records.last().unwrap().time, 7);
    assert!(end.causes("赶路").iter().any(|r| r.id == "解禁"));
    for op in ["贸易 源 港 米 1", "传播 源 港 制陶", "迁移 源 港 1"] {
        let mut s = PORTS.split("事件 1").next().unwrap().to_owned();
        s.push_str(&format!("事件 1 关\n封路 源 港\n事件 2 走\n{op}"));
        assert!(replay(&s).issues[0].contains("封闭"));
    }
}

#[test]
fn a_peace_treaty_changes_both_trade_and_technology() {
    let book = Book::parse(include_str!("../示例/停战.md")).unwrap();
    for (omit, ending, price) in [(false, "磨坊", "3"), (true, "赈册", "5")] {
        let mut opts = Options::default();
        if omit {
            opts.omit.insert("副本".into());
        }
        let run = book.run(&opts);
        assert!(run.ok(), "{:?}", run.issues);
        assert_eq!(field(&run, "状态 明日庵门"), ending);
        assert_eq!(field(&run, "单价 板桥 麦"), price);
        assert_eq!(run.records.iter().find(|r| r.id == "到货").unwrap().time, 2);
        assert_eq!(
            run.state.keys().any(|k| k.to_string() == "技术 板桥 石磨"),
            !omit
        );
    }
}
