use crate::stage::{Alpha, Mat, Obj, Stage, Tex};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const CELL: u32 = 4;

pub fn draws(o: &Obj) -> usize {
    let used: BTreeSet<u16> = o.mesh.tri_mat.iter().copied().collect();
    let sides = o.places().iter().map(|x| x.det() < 0.0).collect::<BTreeSet<_>>().len();
    used.len() * sides
}

pub fn free(st: &Stage, id: &str) -> bool {
    let o = &st.objs[id];
    o.mesh.nt() > 0 && o.rig.is_none() && o.follow.is_none() && o.lod.is_none() && !o.mesh.skinned() && o.mesh.morphs.is_empty() && !st.phys.contains_key(id) && !st.motions.contains_key(id)
}

fn frame(m: &Mesh, x: Xf, t: [usize; 3]) -> Option<Xf> {
    let p = t.map(|v| x.point(m.pos[v]));
    let (a, b) = (sub(p[1], p[0]), sub(p[2], p[0]));
    let l = len(a);
    let n = cross(a, b);
    (l > 1e-6 && len(n) > l * l * 0.02).then(|| {
        let (u, w) = (mul(a, 1.0 / l), norm(n));
        Xf { x: mul(u, l), y: mul(cross(w, u), l), z: mul(w, l), t: p[0] }
    })
}

fn alike(a: &Obj, b: &Obj) -> Option<Xf> {
    let (m, k) = (&a.mesh, &b.mesh);
    let size = |t: &[usize; 3]| { let p = t.map(|v| m.pos[v]); len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) };
    let t = (0..m.nt()).map(|t| m.tri(t)).max_by(|p, q| size(p).total_cmp(&size(q)))?;
    let x = frame(k, b.xf, t)?.mul(frame(m, a.xf, t)?.inverse()?);
    let s = len(x.x);
    if !(0.05..20.0).contains(&s) || (len(x.y) - s).abs() > s * 1e-3 || (len(x.z) - s).abs() > s * 1e-3 {
        return None;
    }
    let (lo, hi) = m.bounds();
    let tol = dist(lo, hi) * len(a.xf.x) * s * 2e-4;
    let near = (0..m.nv()).all(|v| dist(x.point(a.xf.point(m.pos[v])), b.xf.point(k.pos[v])) <= tol);
    let shade = |m: &Mesh| m.col.iter().map(|c| c[0] as f64 + c[1] as f64 + c[2] as f64).sum::<f64>() / m.nv().max(1) as f64;
    (near && (shade(m) - shade(k)).abs() < 90.0).then_some(x)
}

pub fn twins(st: &mut Stage, ids: &mut Vec<String>) -> usize {
    let mut by: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    let geared = crate::budget_join::geared(st);
    for id in ids.iter().filter(|i| free(st, i) && st.objs[*i].inst.is_empty() && !geared.contains(*i)).cloned() {
        let m = &st.objs[&id].mesh;
        let mut b: Vec<u8> = m.idx.iter().flat_map(|i| i.to_le_bytes()).collect();
        b.extend(m.uv.iter().flatten().flat_map(|x| x.to_le_bytes()));
        b.extend(m.mats.join("|").as_bytes());
        b.extend(m.tri_mat.iter().flat_map(|x| x.to_le_bytes()));
        by.entry(crate::fnv(&b)).or_default().push(id);
    }
    let mut saved = 0;
    for mut left in by.into_values() {
        while left.len() > 1 {
            let head = left.remove(0);
            let first = st.objs[&head].clone();
            let mut at = vec![Xf::ID];
            left.retain(|k| match alike(&first, &st.objs[k]) {
                Some(x) => {
                    at.push(x);
                    st.objs.remove(k);
                    ids.retain(|i| i != k);
                    false
                }
                None => true,
            });
            if at.len() > 1 {
                saved += at.len() - 1;
                let mut o = first;
                o.mesh.transform(o.xf);
                (o.xf, o.inst) = (Xf::ID, at);
                st.objs.insert(head, o);
            }
        }
    }
    saved
}

fn plain(m: &Mat) -> bool {
    m.alpha == Alpha::Opaque && [&m.base_tex, &m.normal_tex, &m.data_tex, &m.emit_tex, &m.ao_tex].iter().all(|t| t.is_none()) && m.layers().is_empty()
}

fn recolor(m: &mut Mesh, at: &[Option<[f32; 2]>], name: &str) {
    let mut owner = vec![u16::MAX; m.nv()];
    let mut twin: BTreeMap<(u32, u16), u32> = BTreeMap::new();
    for t in 0..m.nt() {
        let k = m.tri_mat[t];
        for j in t * 3..t * 3 + 3 {
            let v = m.idx[j];
            if owner[v as usize] == u16::MAX {
                owner[v as usize] = k;
            } else if owner[v as usize] != k {
                m.idx[j] = *twin.entry((v, k)).or_insert_with(|| {
                    owner.push(k);
                    m.push_copy(v)
                });
            }
        }
    }
    owner.iter().enumerate().filter(|x| *x.1 != u16::MAX).for_each(|(v, k)| if let Some(uv) = at[*k as usize] { m.uv[v] = uv });
    let mut mats: Vec<String> = Vec::new();
    let map: Vec<u16> = m.mats.iter().zip(at).map(|(n, a)| {
        let n = if a.is_some() { name } else { n };
        mats.iter().position(|x| x == n).unwrap_or_else(|| { mats.push(n.to_string()); mats.len() - 1 }) as u16
    }).collect();
    m.tri_mat.iter_mut().for_each(|k| *k = map[*k as usize]);
    m.mats = mats;
}

pub fn palette(st: &mut Stage, ids: &[String]) -> (usize, usize) {
    let used: BTreeSet<String> = ids.iter().flat_map(|i| { let m = &st.objs[i].mesh; m.tri_mat.iter().map(|k| *k as usize).collect::<BTreeSet<_>>().into_iter().map(|k| m.mats[k].clone()).collect::<Vec<_>>() }).collect();
    let mut by: BTreeMap<String, Vec<(String, Mat)>> = BTreeMap::new();
    for n in used {
        let m = st.mat(&n);
        if plain(&m) {
            let rest: BTreeMap<_, _> = m.params.iter().filter(|p| !["surf.rough", "surf.metal"].contains(&p.0.as_str()) && !p.0.starts_with("pat")).collect();
            by.entry(format!("{}{}{rest:?}", m.kind, m.two_sided)).or_default().push((n, m));
        }
    }
    let (mut from, mut to) = (0, 0);
    for l in by.into_values().flat_map(|l| l.chunks(1024).map(<[_]>::to_vec).collect::<Vec<_>>()).filter(|l| l.len() > 1) {
        let side = (1..=32u32).find(|n| (n * n) as usize >= l.len()).unwrap_or(32).next_power_of_two();
        let px = side * CELL;
        let (mut base, mut data) = (Tex::new(px, px, true), Tex::new(px, px, false));
        let pack = engine_assets::datamap::DataPacker::new(1.0, 1.0, 0.0);
        let to8 = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let mut at: BTreeMap<String, [f32; 2]> = BTreeMap::new();
        for (k, (n, m)) in l.iter().enumerate() {
            let (cx, cy) = (k as u32 % side, k as u32 / side);
            let c = [0, 1, 2].map(|k| crate::color::to_byte(m.base[k]));
            let d = pack.texel(Some([255, to8(m.num("surf.rough")), to8(m.num("surf.metal")), 255]), None, None);
            for i in 0..CELL * CELL {
                let (x, y) = (cx * CELL + i % CELL, cy * CELL + i / CELL);
                base.put(x, y, [c[0], c[1], c[2], 255]);
                data.put(x, y, d);
            }
            at.insert(n.clone(), [(cx as f32 + 0.5) / side as f32, (cy as f32 + 0.5) / side as f32]);
        }
        let mut name = "colors".to_string();
        while st.mats.contains_key(&name) || st.texs.contains_key(&name) {
            name.push('+');
        }
        let mut m = l[0].1.clone();
        (m.base, m.base_tex, m.data_tex, m.recipe) = ([1.0; 4], Some(name.clone()), Some(format!("{name}.data")), None);
        m.put("surf.rough_map", 1.0);
        m.put("surf.metal", 1.0);
        st.texs.insert(name.clone(), Arc::new(base));
        st.texs.insert(format!("{name}.data"), Arc::new(data));
        st.mats.insert(name.clone(), m);
        for id in ids {
            let spot: Vec<Option<[f32; 2]>> = st.objs[id].mesh.mats.iter().map(|n| at.get(n).copied()).collect();
            if spot.iter().any(Option::is_some) {
                recolor(&mut st.objs.get_mut(id).expect("在名单里").mesh, &spot, &name);
            }
        }
        (from, to) = (from + l.len(), to + 1);
    }
    (from, to)
}
