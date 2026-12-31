use crate::ask::r;
use crate::script::Core;
use crate::space::World;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const LOOK: u32 = 320;

fn hidden(b: &crate::mass::Body, tris: &[([V3; 3], u32)], far: f32) -> f32 {
    let dirs: Vec<V3> = (0..32).map(|i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / 32.0;
        let (q, a) = ((1.0 - y * y).sqrt(), 2.399_963 * i as f32);
        [q * a.cos(), y, q * a.sin()]
    }).collect();
    let step = (tris.len() / 6000).max(1);
    let got = crate::par::rows(tris.len().div_ceil(step) as u32, &|i| {
        let (t, _) = &tris[i as usize * step];
        let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        let (area, n) = (len(n) * 0.5, norm_or(n, Y));
        let p = madd(mul(add(add(t[0], t[1]), t[2]), 1.0 / 3.0), n, far * 1e-5);
        (area, dirs.iter().filter(|d| dot(**d, n) > 0.05).all(|d| b.cast(p, *d, far).is_some()))
    });
    let (all, shut) = got.iter().fold((0.0, 0.0), |(a, s), (x, h)| (a + x, s + if *h { *x } else { 0.0 }));
    if all > 0.0 { shut / all } else { 0.0 }
}

pub fn report(core: &Core, w: &World) -> Result<Value, ApiError> {
    let st = core.ctx.get::<Stage>();
    let (mut tris, mut stored, mut draws, mut odd) = (0usize, 0usize, 0usize, 0usize);
    let mut mats: BTreeSet<&String> = BTreeSet::new();
    let mut same: HashMap<String, usize> = HashMap::new();
    for o in st.objs.values().filter(|o| o.mesh.nt() > 0) {
        tris += o.mesh.nt() * o.copies();
        stored += o.mesh.nt();
        let used: BTreeSet<u16> = o.mesh.tri_mat.iter().map(|m| *m as u16).collect();
        draws += used.len();
        mats.extend(used.iter().filter_map(|m| o.mesh.mats.get(*m as usize)));
        *same.entry(crate::glb_same::shape(&o.mesh)).or_default() += 1;
        let c = engine_core_mesh::check::check(&o.mesh, 1e-5);
        odd += c.nonmanifold_edges;
    }
    let tex: BTreeSet<&String> = mats.iter().filter_map(|m| st.mats.peek(m)).flat_map(|m| [&m.base_tex, &m.normal_tex, &m.data_tex, &m.emit_tex, &m.ao_tex]).flatten().collect();
    let bytes: usize = tex.iter().filter_map(|t| st.texs.get(*t)).map(|t| t.w as usize * t.h as usize * 4 * 4 / 3).sum();
    let b = crate::feel::scene(core);
    let far = dist(w.lo, w.hi) * 2.0 + 1.0;
    let faces: Vec<([V3; 3], u32)> = b.puts.iter().enumerate().flat_map(|(i, p)| p.s.tris.iter().map(move |t| (t.map(|q| p.x.point(q)), i as u32))).collect();
    let ids: Vec<String> = st.objs.keys().cloned().collect();
    let sc = crate::scene::RScene::quick(st, &ids);
    let (cam, near) = crate::panel::eye(&crate::panel::Look { st, w, sc: &sc, lo: w.lo, hi: w.hi }, None, 1.0);
    let seen = crate::par::rows(LOOK, &|y| (0..LOOK).map(|x| {
        let (o, d) = cam.ray((x as f32 + 0.5) / LOOK as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / LOOK as f32 * 2.0, 1.0);
        b.cast(madd(o, d, near), d, far * 4.0).map(|h| b.name[h.2 as usize])
    }).collect::<Vec<_>>()).concat();
    let mut by: BTreeMap<u32, (usize, [u32; 4])> = BTreeMap::new();
    for (i, n) in seen.iter().enumerate().filter_map(|(i, n)| n.map(|n| (i as u32, n))) {
        let (x, y) = (i % LOOK, i / LOOK);
        let e = by.entry(n).or_insert((0, [x, y, x, y]));
        e.0 += 1;
        e.1 = [e.1[0].min(x), e.1[1].min(y), e.1[2].max(x), e.1[3].max(y)];
    }
    let mut each: BTreeMap<u32, usize> = BTreeMap::new();
    b.puts.iter().enumerate().for_each(|(i, p)| *each.entry(b.name[i]).or_default() += p.s.tris.len());
    let name = |n: u32| b.names[n as usize].as_str();
    let mut heavy: Vec<(f32, Value)> = each.iter().filter(|(_, t)| **t > 1500).filter_map(|(n, t)| {
        let px = by.get(n).map_or(0, |x| x.0);
        let k = *t as f32 / px.max(1) as f32;
        (k > 4.0).then(|| (k * *t as f32, json!({"who": name(*n), "tris": t, "pixels": px})))
    }).collect();
    heavy.sort_by(|a, b| b.0.total_cmp(&a.0));
    let small = by.iter().map(|(n, (_, q))| ((q[2] - q[0] + 1).min(q[3] - q[1] + 1), *n)).min();
    let mut lost: Vec<&str> = each.keys().filter(|n| !by.contains_key(n)).map(|n| name(*n)).filter(|n| !n.is_empty()).collect();
    lost.truncate(8);
    let shown = seen.iter().filter(|x| x.is_some()).count();
    Ok(json!({
        "geometry": {"triangles": tris, "stored": stored, "duplicateMeshes": same.values().filter(|n| **n > 1).map(|n| n - 1).sum::<usize>(), "hiddenFaces": r(hidden(&b, &faces, far)), "nonManifoldEdges": odd},
        "rendering": {"materials": mats.len(), "drawCalls": draws, "textures": tex.len(), "textureMB": (bytes as f64 / 1e5).round() / 10.0},
        "composition": {"coverage": r(shown as f32 / (LOOK * LOOK) as f32), "parts": each.len(), "occluded": each.len() - by.len(), "occludedNames": lost, "smallest": small.map(|(px, n)| json!({"who": name(n), "pixels": px, "of": LOOK}))},
        "tooDense": heavy.into_iter().take(6).map(|x| x.1).collect::<Vec<_>>(),
    }))
}
