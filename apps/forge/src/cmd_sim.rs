use crate::args;
use crate::digest::{Hash, Sink};
use crate::motion::{GONE, Keys};
use crate::stage::{Stage, stage};
use engine_api::{ApiError, Registry, json};

pub fn register(reg: &mut Registry) {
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
            st.motions.extend(done.motions.iter().map(|(k, m)| (k.clone(), m.clone())));
        }
        tell["hash"] = json!(format!("{:032x}", h.end()));
        Ok(tell)
    }).open().inner();
}
