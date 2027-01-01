use crate::args;
use crate::cmd_mesh::brief;
use crate::stage::{Obj, stage};
use engine_api::{ApiError, Registry, json};
use engine_core_mesh::chan::Morph;
use engine_core_mesh::v::*;

pub fn register(reg: &mut Registry) {
    reg.command("garment.drape", "布料垂坠(离线落定):物体 id(一块布,任意三角网格)在重力下落到 colliders 和地面上、静止下来(位置动力学:边保长、隔边保长当抗弯,碰撞体外留 thickness,接触带摩擦);pin 的点不动。结果换成布的形状,或者 as = 存成一个形态键(原形状不动)", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let ob = st.obj(&id)?.clone();
        let mut m = ob.mesh.clone();
        m.transform(ob.xf);
        let mut soup = Vec::new();
        for c in args::strs(a, "colliders") {
            let o = st.obj(&c)?;
            let mut cm = o.mesh.clone();
            cm.transform(o.xf);
            soup.extend((0..cm.nt()).map(|t| cm.tri_pos(t)));
        }
        let above = a["pin_above"].as_f64().map(|x| x as f32);
        let list: Vec<usize> = args::floats(a, "pin").iter().map(|x| *x as usize).collect();
        let pin: Vec<bool> = (0..m.nv()).map(|v| above.is_some_and(|y| m.pos[v][1] >= y) || list.contains(&v)).collect();
        let o = crate::drape::Opts {
            steps: args::u(a, "steps", 240).clamp(1, 20_000), dt: args::f(a, "dt", 1.0 / 60.0).clamp(1e-4, 0.1), iters: args::u(a, "iters", 20).clamp(1, 200),
            gravity: args::f(a, "gravity", 9.81), stretch: args::f(a, "stretch", 1.0).clamp(0.0, 1.0), bend: args::f(a, "bend", 0.05).clamp(0.0, 1.0),
            thickness: args::f(a, "thickness", 0.004).max(0.0), friction: args::f(a, "friction", 0.8).max(0.0), damping: args::f(a, "damping", 0.002).clamp(0.0, 1.0),
            ground: a["ground"].as_f64().map(|x| x as f32),
        };
        let (pos, s) = crate::drape::drape(&m, &pin, &soup, &o);
        let inv = ob.xf.inverse().unwrap_or(Xf::ID);
        let local: Vec<V3> = pos.iter().map(|p| inv.point(*p)).collect();
        let obm = st.obj_mut(&id)?;
        if let Some(name) = a["as"].as_str() {
            let mo = Morph { name: name.to_string(), dpos: local.iter().zip(&obm.mesh.pos).map(|(q, p)| sub(*q, *p)).collect(), dnrm: Vec::new(), weight: 0.0 };
            match obm.mesh.morph(name) { Some(i) => obm.mesh.morphs[i] = mo, None => obm.mesh.morphs.push(mo) }
        } else {
            obm.mesh.pos = local;
            crate::cmd_geo::smooth(&mut obm.mesh);
        }
        let mut out = brief(&id, &obm.mesh);
        out["speed_m_s"] = json!(s.speed);
        out["inside"] = json!(s.inside);
        out["max_stretch"] = json!(s.stretch);
        out["pinned"] = json!(pin.iter().filter(|p| **p).count());
        Ok(out)
    })
    .arg("id", "string", "布")
    .opt("colliders", "string[]", "", "碰撞体(身体、桌子、椅子)")
    .opt("ground", "number", "没有", "地面的高度")
    .opt("pin_above", "number", "", "y 高于它的点钉住(挂着的帘子、披风的肩)")
    .opt("pin", "number[]", "", "钉住的顶点号")
    .opt("steps", "number", "240", "走几步")
    .opt("dt", "number", "1/60", "每步几秒")
    .opt("iters", "number", "20", "每步拆成几个子步(子步越多越拉不长)")
    .opt("gravity", "number", "9.81", "重力")
    .opt("stretch", "number", "1", "抗拉(0 … 1)")
    .opt("bend", "number", "0.05", "抗弯(0 … 1;越大越挺)")
    .opt("thickness", "number", "0.004", "离碰撞体留多厚(米)")
    .opt("friction", "number", "0.8", "摩擦系数(沿接触面滑得动的门槛 = 它 × 压进去的深度)")
    .opt("damping", "number", "0.002", "每个子步速度去掉几成")
    .opt("as", "string", "", "存成这个名字的形态键(不给 = 直接换形状)")
    .ret("{id: string, verts: number, tris: number, speed_m_s: number, inside: number, max_stretch: number, pinned: number}")
    .example(r#"{"id": "cloth", "colliders": ["table"], "ground": 0, "steps": 300}"#);

    reg.command("scene.pack", "合批:几个静态物体并成一个物体 id,能并的材质并成一份(底色贴图排进一张 size 见方的图集、UV 换过去,底色乘进顶点色)—— 少画几次。带法线 / 粗糙金属 / 自发光 / 遮蔽贴图、UV 平铺(出了 0 … 1)、半透明的材质原样留着。原来的物体删掉(keep = 留着)", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let ids = st.pick(&args::strs(a, "ids"))?;
        if ids.is_empty() {
            return Err(ApiError::bad_args("No objects to merge"));
        }
        let p = crate::atlas::pack(st, &ids, &id, args::u(a, "size", 2048).clamp(64, 8192))?;
        if !args::b(a, "keep", false) {
            for i in &ids {
                st.objs.remove(i);
            }
        }
        st.mats.extend(p.mats);
        st.texs.extend(p.texs.into_iter().map(|(k, t)| (k, std::sync::Arc::new(t))));
        st.objs.insert(id.clone(), Obj::new(p.mesh));
        let mut out = brief(&id, &st.objs[&id].mesh);
        out["draws"] = json!([p.draws_before, p.draws_after]);
        out["atlas_fill"] = json!(p.fill);
        out["kept_mats"] = json!(p.kept);
        Ok(out)
    })
    .arg("id", "string", "并成的物体")
    .opt("ids", "string[]", "全部", "要并的物体")
    .opt("size", "number", "2048", "图集边长")
    .opt("keep", "boolean", "false", "原来的物体留着")
    .ret("{id: string, verts: number, tris: number, draws: [number, number], atlas_fill: number[], kept_mats: string[]}")
    .example(r#"{"id": "street", "ids": ["lamp", "bench", "bin"], "size": 2048}"#);
}
