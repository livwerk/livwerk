use super::Worlds;
use super::build::{Kinds, Skin, build, water};
use super::kind::{FAR, LEAF, average, far};
use super::spec::Spec;
use crate::stage::{Obj, Stage};
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

const TRI: usize = 240;
const COPY: usize = 200;
const ROOM: f64 = 1600.0;

struct Eye {
    at: V3,
    px: f32,
}

fn eyes(a: &Value) -> Vec<Eye> {
    a["eyes"].as_array().into_iter().flatten().map(|e| {
        let f = |k: usize| e[k].as_f64().unwrap_or(0.0) as f32;
        Eye { at: [f(0), f(1), f(2)], px: f(3) }
    }).collect()
}

pub fn lay(w: &mut Worlds, st: &mut Stage, a: &Value, specs: &[Spec], kinds: &Kinds) -> Result<Value, ApiError> {
    let world = crate::args::s(a, "world", "").to_string();
    let (eyes, tau) = (eyes(a), crate::args::f(a, "tau", 1.0));
    let most = a["most"].as_f64().unwrap_or(3e6) as usize;
    let live: Vec<&Spec> = specs.iter().filter(|s| !s.empty).collect();
    let tile = |n: &str| st.tiles.get(n).map_or(1.0, |t| t[0]).max(1e-3);
    let texs: BTreeMap<_, _> = st.mats.iter().filter(|(n, _)| live.iter().any(|s| s.mat == **n || s.ways.iter().any(|w| w.mat == **n))).map(|(n, m)| {
        let t = m.base_tex.iter().filter_map(|t| Some((t.clone(), st.texs.get(t)?.clone()))).collect();
        (n.clone(), average(m, &t))
    }).collect();
    let skin = Skin { name: &|n| n.to_string(), tile: &tile, tint: &|n| texs.get(n).copied().unwrap_or([1.0; 3]) };
    let parts = crate::par::rows(live.len() as u32, &|i| build(live[i as usize], kinds, &skin));
    let mut crowd: BTreeMap<(String, usize), Vec<Xf>> = BTreeMap::new();
    for (s, b) in live.iter().zip(&parts) {
        let home = Xf::translate([s.origin[0], 0.0, s.origin[1]]);
        for g in &b.groups {
            let k = &kinds[&g.kind];
            for x in &g.at {
                let x = home.mul(*x);
                let big = len(x.y).max(1e-3);
                if g.kind.ends_with(super::INSIDE) && eyes.iter().all(|e| dist(e.at, x.t) > k.wide * big + 25.0) {
                    continue;
                }
                let want = if g.lods.len() == 1 { 0.0 } else { eyes.iter().map(|e| (dist(e.at, x.t) - k.wide * big * 0.5).max(0.3) / e.px).fold(f32::MAX, f32::min) * tau / big };
                let i = if g.lods.len() == 1 { g.lods[0] } else { k.pick(want) };
                crowd.entry((g.kind.clone(), i)).or_default().push(x);
            }
        }
    }
    let own: usize = parts.iter().flat_map(|b| &b.meshes).map(|m| m.1.nt()).sum();
    let (mut stored, mut shown) = (own, own);
    for ((k, i), l) in &crowd {
        let nt = kinds[k].lods[*i].mesh.nt();
        stored += if nt * l.len() > crate::scene::CROWD { nt + l.len() / 2 } else { nt * l.len() };
        shown += nt * l.len();
    }
    let used: std::collections::BTreeSet<&String> = crowd.keys().map(|k| &k.0).collect();
    let texels: usize = used.iter().flat_map(|k| kinds[*k].texs.values()).map(|t| (t.w * t.h) as usize).sum();
    let mb = (stored * TRI + crowd.values().map(Vec::len).sum::<usize>() * COPY + texels * 4) as f64 / 1e6;
    let mut levels = vec![0usize; live.iter().map(|s| s.at[0] as usize + 1).max().unwrap_or(0)];
    live.iter().for_each(|s| levels[s.at[0] as usize] += 1);
    let over = stored > most || mb > ROOM;
    let told = json!({"tiles": live.len(), "levels": levels, "tris": stored, "shown": shown, "mb": mb.round(), "over": over});
    if over {
        return Ok(told);
    }
    for id in w.laid.remove(&world).unwrap_or_default() {
        st.objs.remove(&id);
    }
    for (name, two) in [(FAR, false), (LEAF, true)] {
        st.mats.insert(name.into(), far(two));
    }
    let mut ids = Vec::new();
    let mut put = |st: &mut Stage, id: String, o: Obj| {
        st.objs.insert(id.clone(), o);
        ids.push(id);
    };
    for (s, b) in live.iter().zip(parts) {
        for (n, m) in b.meshes {
            let [l, i, j] = s.at;
            put(st, format!("{world}.{n} {l}/{i}/{j}"), Obj { xf: Xf::translate([s.origin[0], 0.0, s.origin[1]]), ..Obj::new(m) });
        }
    }
    for ((k, i), at) in crowd {
        let kind = &kinds[&k];
        for (n, m) in &kind.mats {
            st.mats.insert(n.clone(), m.clone());
        }
        for (n, t) in &kind.texs {
            st.texs.insert(n.clone(), t.clone());
        }
        let id = if i == 0 { format!("{world}.{k}") } else { format!("{world}.{k}~{}", i + 1) };
        let mut mesh = kind.lods[i].mesh.clone();
        kind.moves.iter().filter(|_| i == 0).for_each(|m| mesh.append(&m.mesh, Xf::ID));
        put(st, id.clone(), Obj { inst: at, proto: Some(id), ..Obj::new(mesh) });
    }
    if let Some(s) = specs.iter().find(|s| s.sea.is_some())
        && let Some(mut m) = water(s, "world.sea", a["wide"].as_f64().unwrap_or(4e4) as f32)
    {
        let mut x = crate::stage::Mat { base: [0.012, 0.045, 0.06, 1.0], ..Default::default() };
        x.put("surf.rough", 0.12);
        st.mats.insert("world.sea".into(), x);
        m.nrm.fill(Y);
        put(st, format!("{world}.sea"), Obj::new(m));
    }
    st.scans.extend(ids.iter().filter(|i| !st.scans.contains(i)).cloned().collect::<Vec<_>>());
    w.laid.insert(world, ids);
    Ok(told)
}
