use engine_api::{Command, Registry};

pub struct Section<'a> {
    pub title: String,
    pub cmds: Vec<&'a Command>,
}

fn pick<'a>(reg: &'a Registry, plugin: &str) -> Vec<&'a Command> {
    crate::studio::commands(reg).filter(|c| c.plugin == plugin).collect()
}

pub fn sections(reg: &Registry) -> Vec<Section<'_>> {
    let plugins = reg.plugins();
    let at = plugins.iter().position(|p| *p == "forge").unwrap_or(plugins.len());
    let extra = plugins.get(at + 1..).unwrap_or(&[]);
    let mut out = vec![Section { title: "livwerk 自己的命令".into(), cmds: pick(reg, "forge") }];
    for p in extra {
        out.push(Section { title: format!("插件 {p} 的命令"), cmds: pick(reg, p) });
    }
    let engine: Vec<&Command> = crate::studio::commands(reg).filter(|c| c.plugin != "forge" && !extra.contains(&c.plugin)).collect();
    let title = if crate::studio::on() { "出图的布置:相机、灯、天光、背景、雾、色调" } else { "引擎(Pulse)的命令:出图的布置(相机、灯、环境、雾、风格)用它们,和游戏里同一套" };
    out.push(Section { title: title.into(), cmds: engine });
    out.retain(|s| !s.cmds.is_empty());
    out
}

pub fn shared_prefixes(reg: &Registry) -> Vec<&'static str> {
    let plugins = reg.plugins();
    let at = plugins.iter().position(|p| *p == "forge").unwrap_or(plugins.len());
    let extra = plugins.get(at + 1..).unwrap_or(&[]);
    let prefix = |c: &Command| c.name.split_once('.').map_or(c.name, |x| x.0);
    let mine: std::collections::BTreeSet<&'static str> = reg.commands().filter(|c| c.plugin == "forge").map(prefix).collect();
    let theirs: std::collections::BTreeSet<&'static str> = reg.commands().filter(|c| c.plugin != "forge" && !extra.contains(&c.plugin)).map(prefix).collect();
    mine.intersection(&theirs).copied().collect()
}

pub fn warning(reg: &Registry) -> String {
    if crate::studio::on() {
        return String::new();
    }
    let shared = shared_prefixes(reg);
    if shared.is_empty() { String::new() } else { format!("注意:livwerk 和引擎都有这些前缀的命令:{}。同一个前缀两边管的东西不同(引擎的管世界里的角色,livwerk 的管工作台上的物体),给新加的那边换个前缀。\n", shared.join("、")) }
}

pub fn rank(secs: &[Section], name: &str) -> usize {
    secs.iter().position(|s| s.cmds.iter().any(|c| c.name == name)).unwrap_or(secs.len())
}
