use storyworld_core::{Book, Key, Options, Run, Value, report};

const PORT: &str = include_str!("../示例/雾港.md");
const SPACE: &str = include_str!("../示例/远星站.world");

fn play(src: &str) -> Run {
    Book::parse(src).unwrap().run(&Options::default())
}
fn skip(src: &str, id: &str) -> Run {
    Book::parse(src).unwrap().run(&Options {
        omit: [id.into()].into(),
        ..Options::default()
    })
}
fn stop(src: &str, time: u64) -> Run {
    Book::parse(src).unwrap().run(&Options {
        until: Some(time),
        ..Options::default()
    })
}
fn label(r: &Run, name: &str) -> String {
    r.state[&Key::State(name.into())].to_string()
}

#[test]
fn character_drives_cascade_and_law() {
    let a = play(PORT);
    let b = skip(PORT, "下水");
    assert!(a.ok() && b.ok());
    assert_eq!(label(&a, "通航规约"), "双灯为令");
    assert_eq!(label(&b, "通航规约"), "两名瞭望员签字");
    assert_eq!(label(&b, "堤民"), "分食存粮");
    let chain = a.causes("立约");
    for id in ["下水", "认哨", "预警", "@预警/1", "启航", "开门", "老哨"] {
        assert!(chain.iter().any(|e| e.id == id), "{id}");
    }
    assert_eq!(play(PORT), a);
    assert!(skip(PORT, "不存在").issues[0].contains("没有可跳过"));
}

#[test]
fn calendar_progresses_after_last_scene_and_stops_at_cutoff() {
    let src = "世界 钟\n状态 门 开\n反应 关门\n等待 出门 12\n设置 门 关\n事件 1 出门\n结局 关门";
    assert_eq!(label(&stop(src, 12), "门"), "开");
    assert_eq!(play(src).records.last().unwrap().time, 13);
    assert_eq!(label(&play(src), "门"), "关");
    assert_eq!(label(&stop(PORT, 5), "潮汐"), "高潮");
    assert!(stop(PORT, 0).ok());
    assert!(!skip(src, "出门").ok());
}

#[test]
fn cycles_pause_when_life_support_returns() {
    let a = play(SPACE);
    let b = skip(SPACE, "考核");
    assert!(a.ok() && b.ok());
    let oxygen = Key::Resource("氧气".into());
    assert_eq!(a.state[&oxygen], Value::Number(4));
    assert_eq!(b.state[&oxygen], Value::Number(1));
    assert_eq!(label(&b, "维修"), "放弃");
    assert_eq!(label(&a, "轮值公约"), "公开考核");
    assert_eq!(label(&b, "轮值公约"), "救生船临时法");
    assert_eq!(
        stop(SPACE, 3).state[&Key::Person("阿岚".into())],
        Value::Absent
    );
}

#[test]
fn routes_and_handoffs_require_co_presence() {
    let src = "世界 车站\n地点 南\n地点 北\n路线 南 北 3\n人物 甲 南\n人物 乙 北\n取得 票 甲\n事件 1 行\n出发 甲 北\n事件 4 见\n在 北 甲 乙\n移交 票 甲 乙";
    assert!(play(src).ok());
    assert!(play(&src.replace("4 见", "3 见")).issues[0].contains("途中"));
    assert!(play(&src.replace("南 北", "北 南")).issues[0].contains("没有从南到北"));
    assert!(!play(&src.replace("出发 甲 北", "移交 票 甲 乙")).ok());
    assert!(!play(&format!("{src}\n事件 5 丢\n用尽 票 甲")).ok());
    assert!(
        !play(&format!(
            "{src}\n事件 5 丢\n用尽 票 乙\n事件 6 再拿\n取得 票 乙"
        ))
        .ok()
    );
}

#[test]
fn partial_changes_and_scheduled_jobs_do_not_leak() {
    let src = "世界 测试\n人物 甲\n人物 乙\n资源 金 1\n状态 天气 晴\n事件 0 错误\n得知 甲 暴雨\n传讯 甲 乙 暴雨 1\n设置 天气 雨\n改变 资源 金 -2";
    let result = play(src);
    assert!(result.issues[0].contains("不足"));
    assert_eq!(label(&result, "天气"), "晴");
    assert!(result.records.is_empty());
    assert!(
        !result
            .state
            .contains_key(&Key::Knowledge("甲".into(), "暴雨".into()))
    );
}

#[test]
fn knowledge_is_personal_and_has_latency() {
    let src = "世界 风信\n人物 甲\n人物 乙\n事件 0 信\n得知 甲 行踪\n传讯 甲 乙 行踪 4\n事件 4 拆\n当 知情 乙 行踪";
    assert!(play(src).ok());
    assert!(!play(&src.replace("4 拆", "3 拆")).ok());
    assert!(!play(&src.replace("得知", "猜测")).ok());
    let leak = "世界 读心\n人物 甲\n人物 乙\n抉择 1 行动 甲\n方案 走\n当 知情 乙 机密\n方案 留";
    assert!(Book::parse(leak).is_err());
}

#[test]
fn payoff_requires_setup_and_real_consequence() {
    let src = "世界 线索\n状态 相认 否\n事件 0 留\n伏笔 旧物\n事件 2 认\n回收 旧物\n设置 相认 是";
    assert!(play(src).ok());
    assert!(skip(src, "留").issues[0].contains("缺少"));
    assert!(skip(src, "认").issues[0].contains("未回收"));
    assert!(play(&src.replace("设置 相认 是", "")).issues[0].contains("空回收"));
    assert!(!play(&format!("{src}\n事件 3 又认\n回收 旧物")).ok());
}

#[test]
fn guard_order_reacts_to_writes_only_once() {
    let src = "世界 接力\n资源 人数 0\n反应 乙\n需要 甲\n改变 资源 人数 1\n反应 甲\n当 资源 人数 >= 1\n改变 资源 人数 1\n事件 1 开始\n改变 资源 人数 1";
    let r = play(src);
    assert_eq!(r.records.len(), 3);
    assert_eq!(r.state[&Key::Resource("人数".into())], Value::Number(3));
    assert!(!play("世界 环\n反应 甲\n需要 乙\n反应 乙\n需要 甲\n结局 甲").ok());
}

#[test]
fn malformed_world_and_overflow_are_errors() {
    for bad in [
        "事件 0 a\n需要 x",
        "事件 0 a\n需要 a",
        "事件 0 a\n事件 1 a",
        "事件 1 a\n参与 乙",
        "事件 0 a\n神谕 火",
        "周期 0 0 3 a",
        "事件 0 a\n改变 性格 甲 乐观 1",
        "事件 1 a\n设置 月相 满月",
    ] {
        assert!(
            Book::parse(&format!("世界 坏输入\n{bad}")).is_err(),
            "{bad}"
        );
    }
    let src = "世界 极限\n资源 金 9223372036854775807\n事件 0 增\n改变 资源 金 1";
    assert!(play(src).issues[0].contains("溢出"));
    assert!(!play("世界 时钟\n事件 18446744073709551615 甲\n反应 乙\n等待 甲 1").ok());
}

#[test]
fn cli_and_browser_share_a_deterministic_log() {
    let out = report::report(PORT, &Options::default());
    assert!(out.contains("记录\t立约\t9\t抉择"));
    assert!(out.contains("现场\t阿穗\t塔楼"));
    assert!(out.contains("变化\t状态 通航规约\t认钟声\t双灯为令"));
    assert_eq!(out, report::report(PORT, &Options::default()));
}

#[test]
fn birth_exit_and_directional_relations() {
    let src = "世界 两人\n地点 岛\n人物 丙 待登场\n人物 丁 岛\n关系 丙 丁 信 0\n关系 丁 丙 信 1\n事件 0 出现\n登场 丙 岛\n事件 1 起誓\n同场 丙 丁\n改变 关系 丁 丙 信 1\n事件 2 离开\n退场 丙";
    let a = play(src);
    assert!(a.ok());
    assert_eq!(
        a.state[&Key::Relation("丙".into(), "丁".into(), "信".into())],
        Value::Number(0)
    );
    assert!(!skip(src, "出现").ok());
    assert!(!play(&format!("{src}\n事件 3 发言\n参与 丙")).ok());
}

const FERRY: &str = include_str!("../示例/渡口.world");

#[test]
fn years_change_skill_and_a_belief_can_be_disproved() {
    let a = play(FERRY);
    let b = skip(FERRY, "对账");
    assert!(a.ok() && b.ok());
    assert_eq!(
        a.state[&Key::Attribute("许禾".into(), "年龄".into())],
        Value::Number(19)
    );
    assert_eq!(
        a.state[&Key::Attribute("许禾".into(), "舵术".into())],
        Value::Number(6)
    );
    assert_eq!(
        a.state[&Key::Belief("许禾".into(), "父亲卷走义渡钱".into())],
        Value::Rejected
    );
    assert_eq!(label(&a, "掌渡人"), "许禾");
    assert_eq!(label(&b, "掌渡人"), "何婶");
    assert_eq!(label(&b, "渡费"), "开春再议");
    assert_eq!(label(&skip(FERRY, "岁首"), "掌渡人"), "何婶");
    assert!(a.dormant["年限"].contains("19"));
}

#[test]
fn world_constraint_reports_the_first_offending_moment() {
    let original = FERRY.replace("年龄 9", "年龄 6");
    assert!(play(&original).ok());
    let broken = original.replace("当 属性 许禾 年龄 >= 18\n", "");
    let r = play(&broken);
    assert!(r.issues[0].contains("年限") && r.issues[0].contains("尚未达到"));
    assert_eq!(r.records.last().unwrap().id, "接印");
    assert!(Book::parse("世界 甲\n反应 乙\n需要 甲\n冲突 不许\n得知 丁 事\n事件 0 甲").is_err());
}

#[test]
fn a_rejected_plan_does_not_add_people_to_the_scene() {
    let src = "世界 岛\n地点 南\n地点 北\n人物 甲 南\n人物 乙 北\n抉择 0 决定 甲\n方案 会面\n同场 甲 乙\n方案 等";
    let r = play(src);
    let event = &r.records[0];
    assert_eq!(event.choice.as_deref(), Some("等"));
    assert!(event.reasons.last().unwrap().contains("乙 在北"));
    assert_eq!(event.people, ["甲".to_owned()].into());
    assert_eq!(event.locations, ["南".to_owned()].into());
}

#[test]
fn scene_names_index_a_story_without_teleporting_anyone() {
    let src = "世界 旅途\n地点 南\n地点 北\n人物 甲 南\n事件 0 望\n场景 南 北\n参与 甲\n事件 1 到\n在 北 甲";
    let r = play(src);
    assert!(r.records[0].locations.contains("北"));
    assert!(r.issues[0].contains("无法出现在北"));
    assert_eq!(r.state[&Key::Person("甲".into())], Value::At("南".into()));
    let born = "世界 年谱\n人物 乙 待登场\n事件 0 出生\n登场 乙\n事件 1 满岁\n参与 乙";
    assert!(play(born).ok());
    assert!(!skip(born, "出生").ok());
    assert!(Book::parse(&format!("地点 南\n{born}")).is_err());
}
