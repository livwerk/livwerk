use crate::args;
use crate::digest::{Hash, Sink};
use crate::motion::{GONE, Keys};
use crate::stage::{Stage, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;

pub fn register(reg: &mut Registry) {
    crate::sim_rope::register(reg);
    reg.command("sim.run", "物理:掉落、碰撞、碎裂、布料、软的东西(go 的 fall、break、cloth、jelly 和 settle 用的)", |ctx, a| {
        let secs = args::f(a, "secs", 4.0).clamp(0.05, 600.0);
        let found = {
            let st: &Stage = ctx.get::<Stage>();
            crate::sim_keep::find(st, a, || Ok::<_, ApiError>(crate::sim::World::new(st, a)?.run(secs)))?
        };
        let done = &found.done;
        let st = stage(ctx);
        let bake = args::b(a, "bake", false);
        let mut h = Hash::default();
        for (n, m) in &done.motions {
            h.text(n);
            match &m.keys {
                Keys::Rigid(l) => l.iter().flat_map(|x| [x.x, x.y, x.z, x.t]).flatten().for_each(|x| h.word(x.to_bits())),
                Keys::Soft(l) => l.iter().flatten().flatten().for_each(|x| h.word(x.to_bits())),
                Keys::Flex(_) => {}
            }
        }
        let shards: Vec<String> = done.shards.iter().map(|s| s.0.clone()).collect();
        let mut tell = json!({"cached": found.cached, "ms": found.ms.round(), "shards": shards, "breaks": done.breaks, "calm": done.calm, "lost": done.lost, "told": done.told});
        if args::b(a, "probe", false) {
            return Ok(tell);
        }
        for (n, o) in &done.shards {
            st.objs.insert(n.clone(), o.clone());
        }
        if bake {
            for (n, m) in &done.motions {
                match &m.keys {
                    Keys::Rigid(l) => match l.last() {
                        Some(x) if *x == GONE => drop(st.objs.remove(n)),
                        Some(x) => { let o = st.obj_mut(n)?; o.xf = x.mul(o.xf); }
                        None => {}
                    },
                    Keys::Flex(_) => {}
                    Keys::Soft(l) => if let Some(p) = l.last() {
                        let o = st.obj_mut(n)?;
                        if p.len() != o.mesh.nv() {
                            return Err(ApiError::bad_args(format!("{n} is a set of instances and cannot be cloth")));
                        }
                        let back = o.xf.inverse().unwrap_or(engine_core_mesh::Xf::ID);
                        o.mesh.pos = p.iter().map(|q| back.point(*q)).collect();
                        o.mesh.nrm = crate::morph::smooth_normals(&o.mesh.pos, &o.mesh.idx);
                    },
                }
            }
        } else {
            for (n, m) in &done.motions {
                if let (Keys::Soft(l), Some(o)) = (&m.keys, st.objs.get(n)) {
                    let (own, want) = (l.first().map_or(0, |p| p.len()), o.mesh.nv());
                    if own != want || !o.inst.is_empty() {
                        return Err(ApiError::bad_args(format!("{n} has {want} vertices and {} instances, but its simulated shape has {own} vertices", o.inst.len())).hint("Report this; the mesh changed between building and simulating"));
                    }
                }
            }
            st.motions.extend(done.motions.iter().map(|(k, m)| (k.clone(), m.clone())));
        }
        tell["hash"] = json!(format!("{:032x}", h.end()));
        Ok(tell)
    }).open().inner();
    reg.command("sim.dice", "软的东西先把大三角形切小,才弯得动(go 的 jelly 用的)", |ctx, a| {
        let (ids, cells) = (args::strs(a, "ids"), args::f(a, "cells", 500.0).max(8.0));
        let st = stage(ctx);
        for id in &ids {
            let o = st.obj_mut(id)?;
            o.realize();
            let (lo, hi) = o.bounds();
            let size = (o.mesh.volume().abs() as f32 * o.xf.det().abs()).max((hi[0] - lo[0]) * (hi[1] - lo[1]) * (hi[2] - lo[2]) * 0.02);
            let edge = engine_core_base::fm::powf(size / cells, 1.0 / 3.0) * 0.62 / engine_core_base::fm::powf(o.xf.det().abs().max(1e-9), 1.0 / 3.0);
            crate::cmd_shade::refine(&mut o.mesh, edge, 90_000);
        }
        Ok(json!({"ids": ids}))
    }).open().inner();
    reg.command("sim.at", "刚才那次模拟里某个物体在某些时刻的位置、范围、速度(simulate 的 at 用的)", |ctx, a| {
        let Some(done) = crate::sim_keep::last() else { return Err(ApiError::bad_args("No simulation has run yet")) };
        let st: &Stage = ctx.get::<Stage>();
        let ids = args::strs(a, "ids");
        let shape = |t: f32| -> Vec<V3> {
            ids.iter().filter_map(|id| {
                let rest = || st.objs.get(id).map(|o| o.whole().pos).unwrap_or_default();
                Some(match done.motions.get(id) {
                    None => rest(),
                    Some(m) => match m.at(t) {
                        Some(x) if x == GONE => return None,
                        Some(x) => rest().iter().map(|p| x.point(*p)).collect(),
                        None => m.shape(t)?,
                    },
                })
            }).flatten().collect()
        };
        let r = |p: V3| p.map(|x| (x as f64 * 1e5).round() / 1e5);
        let out: Vec<Value> = args::floats(a, "times").into_iter().map(|t| {
            let (p, q) = (shape(t), shape(t + 1.0 / 120.0));
            if p.is_empty() || p.len() != q.len() {
                return Value::Null;
            }
            let (lo, hi) = p.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
            let mean = |l: &[V3]| mul(l.iter().fold([0.0; 3], |s, p| add(s, *p)), 1.0 / l.len() as f32);
            json!({"center": r(mul(add(lo, hi), 0.5)), "low": r(lo), "high": r(hi), "velocity": r(mul(sub(mean(&q), mean(&p)), 120.0))})
        }).collect();
        Ok(json!(out))
    }).open().inner();
}
