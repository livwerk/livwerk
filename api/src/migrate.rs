use crate::{ApiError, Doc, StateDef};

pub type MigrateFn = fn(&mut Doc) -> Result<(), ApiError>;

#[derive(Clone, Copy)]
pub struct Migration {
    pub from: u32,
    pub run: MigrateFn,
    pub sample: &'static str,
    pub digest: &'static str,
}

fn others(doc: &Doc, component: &str) -> Doc {
    let mut d = doc.clone();
    d.retain_components(|k| k != component);
    d.versions.remove(component);
    d
}

pub fn upgrade(doc: &mut Doc, states: &[StateDef]) -> Result<Vec<String>, ApiError> {
    let mut notes = Vec::new();
    for s in states {
        let present = doc.entities.values().any(|c| c.contains_key(s.name));
        let Some(file) = doc.versions.get(s.name).copied().or(present.then_some(1)) else { continue };
        if file > s.version {
            return Err(ApiError::new("newer_version", format!("组件 {} 在文件里是第 {file} 版,这个引擎只认到第 {} 版", s.name, s.version))
                .with("component", s.name)
                .with("file", file)
                .with("engine", s.version)
                .hint("这份文件是更新的引擎写的:换新引擎读;如果是手写的文件,检查 #version 行"));
        }
        for v in file..s.version {
            let m = s.migrations.iter().find(|m| m.from == v).ok_or_else(|| {
                ApiError::new("no_migration", format!("组件 {} 没有从第 {v} 版升到第 {} 版的迁移函数", s.name, v + 1)).with("component", s.name).with("from", v).hint("StateDef::migrate(版本, 函数, 样本, 摘要) 补上;engine.audit 会点名")
            })?;
            let before = others(doc, s.name);
            (m.run)(doc).map_err(|e| e.with("component", s.name).with("migrating_from", v))?;
            if others(doc, s.name) != before {
                return Err(ApiError::new("bad_migration", format!("组件 {} 第 {v} 版的迁移函数动了别的组件", s.name)).with("component", s.name).with("from", v));
            }
        }
        if file < s.version {
            notes.push(format!("{} {file}→{}", s.name, s.version));
        }
        if doc.entities.values().any(|c| c.contains_key(s.name)) {
            doc.versions.insert(s.name.to_string(), s.version);
        } else {
            doc.versions.remove(s.name);
        }
    }
    Ok(notes)
}

pub fn audit(states: &[StateDef]) -> Vec<String> {
    let mut out = Vec::new();
    for s in states {
        if s.version == 0 {
            out.push(format!("状态组件 {} 的版本号是 0(从 1 起)", s.name));
        }
        for m in s.migrations.iter().filter(|m| m.from == 0 || m.from >= s.version) {
            out.push(format!("状态组件 {} 交了从第 {} 版起的迁移,但组件现在是第 {} 版(StateDef::version 没跟着加?)", s.name, m.from, s.version));
        }
        for v in 1..s.version {
            let ms: Vec<&Migration> = s.migrations.iter().filter(|m| m.from == v).collect();
            let [m] = ms.as_slice() else {
                out.push(format!("状态组件 {} 现在是第 {} 版,从第 {v} 版升上来的迁移函数要有且只有一个(现在 {} 个):StateDef::migrate", s.name, s.version, ms.len()));
                continue;
            };
            if m.sample.trim().is_empty() {
                out.push(format!("状态组件 {} 第 {v} 版没留样本文档(改格式之前用 world.save 存一份,include_str! 进来)", s.name));
                continue;
            }
            let res = Doc::from_text(m.sample).and_then(|mut d| {
                let claimed = d.versions.get(s.name).copied().unwrap_or(1);
                if claimed != v || !d.entities.values().any(|c| c.contains_key(s.name)) {
                    return Err(ApiError::new("bad_doc", format!("样本里 {} 是第 {claimed} 版或者根本没有这个组件", s.name)));
                }
                upgrade(&mut d, states).map(|_| d)
            });
            match res {
                Err(e) => out.push(format!("状态组件 {} 第 {v} 版的样本升不上来:{}", s.name, e.msg)),
                Ok(d) => {
                    let got = d.digest().1.get(s.name).cloned().unwrap_or_default();
                    if got != m.digest {
                        out.push(format!("状态组件 {} 第 {v} 版的样本升级后摘要是 {got:?},登记的是 {:?}(迁移函数变了?确认无误后把登记的改成新的)", s.name, m.digest));
                    }
                }
            }
        }
    }
    out
}
