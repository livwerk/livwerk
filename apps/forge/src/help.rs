use engine_api::{ApiError, Command, Param, Registry};

pub const TOP: u32 = 300;
pub const PAGE: u32 = 500;
pub const API: u32 = 300;
pub const TASK: u32 = 2400;
pub const PAGES: &[(&str, &str, u32)] = &[
    ("start", include_str!("pages/start.txt"), TOP),
    ("kit", include_str!("pages/kit.txt"), PAGE),
    ("place", include_str!("pages/place.txt"), PAGE),
    ("repeat", include_str!("pages/repeat.txt"), PAGE),
    ("look", include_str!("pages/look.txt"), PAGE),
    ("stock", include_str!("pages/stock.txt"), PAGE),
    ("curvy", include_str!("pages/curvy.txt"), PAGE),
    ("assemble", include_str!("pages/assemble.txt"), PAGE),
    ("scene", include_str!("pages/scene.txt"), PAGE),
    ("inspect", include_str!("pages/inspect.txt"), PAGE),
    ("export", include_str!("pages/export.txt"), PAGE),
    ("params", include_str!("pages/params.txt"), PAGE),
    ("part", include_str!("pages/part.txt"), PAGE),
    ("project", include_str!("pages/project.txt"), PAGE),
    ("game", include_str!("pages/game.txt"), PAGE),
    ("fit", include_str!("pages/fit.txt"), PAGE),
    ("render", include_str!("pages/render.txt"), PAGE),
    ("film", include_str!("pages/film.txt"), PAGE),
    ("physics", include_str!("pages/physics.txt"), PAGE),
    ("asset", include_str!("pages/asset.txt"), PAGE),
    ("organic", include_str!("pages/organic.txt"), PAGE),
    ("tree", include_str!("pages/tree.txt"), PAGE),
    ("building", include_str!("pages/building.txt"), PAGE),
    ("photo", include_str!("pages/photo.txt"), PAGE),
    ("print", include_str!("pages/print.txt"), PAGE),
    ("crowd", include_str!("pages/crowd.txt"), PAGE),
    ("budget", include_str!("pages/budget.txt"), PAGE),
    ("finish", include_str!("pages/finish.txt"), PAGE),
    ("script", include_str!("pages/script.txt"), PAGE),
];
const EXAMPLES: &str = include_str!("pages/examples.txt");
const ALIAS: &[(&str, &str)] = &[("guide", "start"), ("terrain", "building"), ("parts", "part"), ("shapes", "kit"), ("kit shapes", "kit"), ("kit all", "start"), ("kit place", "place"), ("kit repeat", "repeat"), ("kit look", "look"), ("kit stock", "stock"), ("kit ware", "stock"), ("kit curvy", "curvy"), ("kit assemble", "assemble"), ("material", "look"), ("select", "repeat"), ("state", "export"), ("interact", "export"), ("diff", "inspect"), ("pick", "inspect"), ("report", "inspect"), ("lock", "inspect"), ("vary", "inspect"), ("extract", "part"), ("snow", "render"), ("lowpoly", "budget"), ("detail", "budget"), ("api", "start")];

const _: () = {
    let mut i = 0;
    while i < PAGES.len() {
        assert!(crate::context::tokens(PAGES[i].1) <= PAGES[i].2, "说明页超预算了(livwerk context 看各页多少):删旧的、并重复的,或者挪进报错和例子,不要放宽上限");
        i += 1;
    }
};

pub const BRIEF: &str = "livwerk:用 JS 写参数化三维模型。\n\
    \x20 livwerk run <目录 | 脚本> [--preview | --draft] [--var 名=值] [--out 目录]\n\
    \x20 livwerk search | add | registry   查零件、复制源码、生成源码目录(help add)\n\
    \x20 livwerk ask <脚本> [问法]     查毛病、问距离\n\
    \x20 livwerk inspect | pick | diff | report | vary | extract | tune   看图、查像素、比改动、量指标、比参数、取零件、写回参数(help inspect)\n\
    \x20 livwerk export <脚本> --target web|mobile|print|blender|unity\n\
    \x20 livwerk help [页 | 名字…]     写法;先看 help kit\n\
    \x20 livwerk steps | back | fit | pack | lock | types | context | call | mcp | serve | version | stop   help cli\n";

const CLI: &str = "--studio 只露建模和出图的命令;--json 完整结果;--quiet 有毛病才出声;--live 常驻着跑,livwerk stop 关\n\
    --views iso,front --cell 512 --no-sheet --no-check --no-cache --budget web --detail low --render none --fmesh 配合 --out\n\
    --parts 目录 --assets 目录  part:、asset: 去哪找(缺省脚本旁的 parts/、assets/ 和 LIVWERK_PARTS、LIVWERK_ASSETS)\n\
    --trust 放开对别人代码的限制(.livwerk.zip、装来的包缺省只能读项目目录、只能写 --out)\n\
    fit <脚本> --ref 照片 --out 目录;pack <脚本> [--card 卡];steps、back <脚本> [第几步];types --out livwerk.d.ts;context 看说明占多少上下文\n\
    livwerk call <命令> 后面的参数:\n\
    \x20 键=值        按参数表里的类型认:数、true / false、字符串原样、数组写 a,b,c(或 JSON)\n\
    \x20 键:=JSON     照 JSON 用\n\
    \x20 '{…}'        整个参数给一个 JSON 对象\n\
    退出码:0 成功;3 体检没过;1 出错(报错带 msg、ctx、hint)。\n";

fn cut(s: &str, stops: &[char], max: usize) -> (String, bool) {
    let (mut out, mut deep) = (String::new(), 0i32);
    for (i, c) in s.chars().enumerate() {
        if (deep == 0 && stops.contains(&c) && (c == '。' && i > 1 || i > 5)) || i >= max {
            let more = s.chars().skip(i + 1).filter(|c| c.is_alphanumeric()).count() > 3;
            return (out.trim_end().to_string(), more);
        }
        deep += match c {
            '(' | '[' | '{' => 1,
            ')' | ']' | '}' => -1,
            _ => 0,
        };
        out.push(c);
    }
    (out, false)
}

pub fn title(c: &Command) -> &str {
    let at = c.doc.char_indices().enumerate().find(|(n, (_, ch))| *ch == '。' || (*n > 4 && matches!(ch, '(' | ':' | ';'))).map_or(c.doc.len(), |(_, (b, _))| b);
    c.doc[..at].split(" ——").next().unwrap_or(c.doc)
}

fn param(p: &Param, full: bool) -> String {
    if full {
        return match p.default {
            None => format!("  {}: {}    必填。{}\n", p.name, p.ty, p.doc),
            Some(d) => format!("  {}?: {}    缺省 {}。{}\n", p.name, p.ty, d, p.doc),
        };
    }
    let (doc, more) = cut(p.doc, &['。', '(', ';', ':'], 40);
    let wide = p.ty.chars().count() > 34;
    let ty = if wide { "{…}" } else { p.ty };
    let set = p.default.filter(|d| d.chars().count() <= 14 && *d != "无" && !d.starts_with("不改") && !d.is_empty()).map_or(String::new(), |d| format!(" = {d}"));
    format!("  {}{} {}{}  {}{}\n", p.name, if p.default.is_none() { "*" } else { "" }, ty, set, doc, if more || wide { " …" } else { "" })
}

const PLACING: [&str; 4] = ["mat", "at", "rot", "scale"];

fn usage(c: &Command, full: bool) -> String {
    let list = crate::studio::params(c);
    if full {
        let mut out = format!("{}\n  {}\n参数:\n", c.name, c.doc);
        list.iter().for_each(|p| out.push_str(&param(p, true)));
        if !c.returns.is_empty() && list.len() == c.params.len() {
            out.push_str(&format!("返回:{}\n", c.returns));
        }
        if !c.example.is_empty() {
            out.push_str(&format!("例:livwerk.{}({})\n", c.name, c.example));
        }
        return out;
    }
    let (doc, more) = cut(c.doc, &['。'], 110);
    let mut out = format!("{}  {}{}\n", c.name, doc, if more { " …" } else { "" });
    let placed = PLACING.iter().all(|n| list.iter().any(|p| p.name == *n));
    for p in list.iter().filter(|p| !placed || !PLACING.contains(&p.name)) {
        out.push_str(&param(p, false));
    }
    if placed {
        out.push_str("  mat at rot scale  材质、位置(米)、欧拉角(度)、放大倍数\n");
    }
    if !c.example.is_empty() {
        out.push_str(&format!("例:livwerk.{}({})\n", c.name, c.example));
    }
    if out.contains(" …\n") {
        out.push_str(&format!("… = 还有细节:help {} <参数名>,或 help {} full\n", c.name, c.name));
    }
    out
}

fn groups(reg: &Registry) -> String {
    let secs = crate::sections::sections(reg);
    let mut out = crate::sections::warning(reg);
    for s in &secs {
        let mut counts = std::collections::BTreeMap::new();
        for c in &s.cmds {
            *counts.entry(c.name.split_once('.').map_or(c.name, |x| x.0)).or_insert(0usize) += 1;
        }
        out.push_str(&format!("{}:{}\n", s.title, counts.iter().map(|(g, n)| format!("{g} {n}")).collect::<Vec<_>>().join("、")));
    }
    out
}

fn lines<'a>(l: impl Iterator<Item = &'a Command>) -> String {
    l.map(|c| format!("  {:<16} {}\n", c.name, title(c))).collect()
}

fn example(name: &str) -> Result<String, ApiError> {
    let bare = name.trim_start_matches("Piece");
    EXAMPLES.lines().find_map(|l| l.strip_prefix(bare)?.strip_prefix(' ')).map(str::to_string).ok_or_else(|| ApiError::not_found(format!("{name} 没有单独的例子")).hint(format!("help {name} 看写法")))
}

pub fn has_example(name: &str) -> bool {
    EXAMPLES.lines().any(|l| l.split(' ').next() == Some(name))
}

pub fn help(reg: &Registry, topic: &[&str]) -> Result<String, ApiError> {
    let key = topic.join(" ");
    let key = ALIAS.iter().find(|a| a.0 == key).map_or(key.as_str(), |a| a.1);
    if key.is_empty() || key == "start" {
        return Ok(PAGES[0].1.into());
    }
    if let Some(p) = PAGES.iter().find(|p| p.0 == key) {
        return Ok(p.1.into());
    }
    if let [names @ .., "example"] = topic && !names.is_empty() {
        return names.iter().map(|n| example(n)).collect::<Result<Vec<_>, _>>().map(|l| l.join("\n"));
    }
    if let ["api" | "kit", names @ ..] = topic && !names.is_empty() {
        return crate::types::signatures_for(reg, names);
    }
    match key {
        "all" => return Ok(crate::sections::sections(reg).iter().map(|s| format!("{}({} 条):\n{}", s.title, s.cmds.len(), lines(s.cmds.iter().copied().filter(|c| !c.inner)))).collect()),
        "groups" => return Ok(groups(reg)),
        "cli" => return Ok(CLI.into()),
        _ => {}
    }
    let first = crate::studio::info(reg, topic[0]);
    if let (Some(c), [_, rest @ ..]) = (first, topic) {
        if rest == ["full"] {
            return Ok(usage(c, true));
        }
        if !rest.is_empty() && rest.iter().all(|n| !n.contains('.')) {
            let known = crate::studio::params(c);
            return rest.iter().map(|n| {
                known.iter().find(|p| p.name == *n).map(|p| param(p, true)).ok_or_else(|| ApiError::not_found(format!("{} 没有参数 {n};有 {}", c.name, known.iter().map(|p| p.name).collect::<Vec<_>>().join("、"))))
            }).collect();
        }
    }
    if !topic.iter().any(|t| crate::studio::info(reg, t).is_some()) && let Ok(s) = crate::types::signatures_for(reg, topic) {
        return Ok(s);
    }
    let mut out = Vec::new();
    for t in topic {
        if let Some(p) = PAGES.iter().find(|p| p.0 == *t) {
            out.push(p.1.to_string());
            continue;
        }
        if crate::studio::info(reg, t).is_none() && let Ok(s) = crate::types::signatures_for(reg, &[t]) {
            out.push(s);
            continue;
        }
        if let Some(c) = crate::studio::info(reg, t) {
            out.push(usage(c, false));
            continue;
        }
        let head = format!("{}.", t.trim_end_matches('.'));
        let hits: Vec<&Command> = crate::studio::commands(reg).filter(|c| !c.inner && c.name.starts_with(&head)).collect();
        let (main, rest): (Vec<&Command>, Vec<&Command>) = hits.iter().partition(|c| hits.len() <= 12 || crate::studio::CORE.contains(&c.name));
        let mut list = lines(main.into_iter());
        if !rest.is_empty() {
            list.push_str(&format!("  另外还有:{}\n", rest.iter().map(|c| c.name).collect::<Vec<_>>().join(" ")));
        }
        if list.is_empty() {
            let near: Vec<&str> = crate::studio::commands(reg).filter(|c| !c.inner && (c.name.contains(t) || c.doc.contains(t))).map(|c| c.name).take(12).collect();
            let like = crate::types::closest(t);
            let more = match like {
                Some(l) => format!(",最像的是 {l}"),
                None if near.is_empty() => String::new(),
                None => format!(";提到它的命令:{}", near.join("、")),
            };
            return Err(ApiError::not_found(format!("没有 {t}{more}")).hint("help 看全部名字,help groups 看命令组"));
        }
        out.push(list);
    }
    Ok(out.join("\n"))
}
