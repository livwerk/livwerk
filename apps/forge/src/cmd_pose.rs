use crate::args;
use crate::cmd_mesh::brief;
use crate::stage::{Obj, stage};
use engine_api::{Registry, json};

pub fn register(reg: &mut Registry) {
    reg.command("clip.pose", "把物体按片段 clip 在 time 那一刻的姿势摆好(蒙皮的按权重混、跟骨的刚性跟,片段里的形态键轨道和物体自己的缺省权重一起叠上;和 film.render 摆姿势是同一份),存成新物体 <id><suffix>:世界坐标、不带骨架和形态键。之后 mesh.select 的 inside 量穿模、view.sheet 看形状。没给 clip = 静止姿势(只叠不为 0 的形态键)", |ctx, a| {
        let st = stage(ctx);
        let ids = st.pick(&args::strs(a, "ids"))?;
        let suffix = args::s(a, "suffix", ".posed").to_string();
        let posed = crate::cmd_film::posed_at(st, a, &ids, args::f(a, "time", 0.0))?;
        let mut out = Vec::new();
        for id in &ids {
            let o = st.obj(id)?;
            let mut m = o.mesh.clone();
            match posed.get(id) {
                Some((p, n)) => {
                    m.pos = p.clone();
                    m.nrm = n.clone();
                }
                None => m.transform(o.xf),
            }
            m.joints.clear();
            m.weights.clear();
            m.morphs.clear();
            let name = format!("{id}{suffix}");
            out.push(brief(&name, &m));
            st.objs.insert(name, Obj::new(m));
        }
        Ok(json!({"objects": out}))
    })
    .opt("ids", "string[]", "全部", "摆哪些物体")
    .opt("clip", "string", "无", "片段名(和 film.render 的 clip 一样)")
    .opt("time", "number", "0", "片段里的哪一刻(秒)")
    .opt("suffix", "string", "\".posed\"", "新物体名 = 原名 + 它")
    .ret("{objects: object[]}")
    .example(r#"{"ids": ["body", "top"], "clip": "arms_down", "time": 0.5}"#);
}
