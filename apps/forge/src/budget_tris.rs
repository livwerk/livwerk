use crate::budget_join::Group;
use crate::budget_level::Ladder;
use crate::stage::{Alpha, Mat, Obj, Stage};
use engine_api::{ApiError, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet};

pub fn area(m: &Mesh) -> f64 {
    (0..m.nt()).map(|t| len(m.face_normal(t)) as f64 * 0.5).sum()
}

pub fn spread(o: &Obj) -> f64 {
    let s: f64 = o.places().iter().map(|x| (len(x.x) as f64 * len(x.y) as f64 + len(x.y) as f64 * len(x.z) as f64 + len(x.z) as f64 * len(x.x) as f64) / 3.0).sum();
    area(&o.mesh) * s
}

fn glows(m: &Mat) -> bool {
    m.alpha != Alpha::Opaque || m.emit_tex.is_some() || m.num("surf.emit") > 0.0 || m.rgb("surf.emit_rgb").iter().any(|x| *x > 0.0) || m.num("surf.transmit") > 0.0
}

fn solid(st: &Stage, m: &Mesh) -> Vec<bool> {
    let ok: Vec<bool> = m.mats.iter().map(|n| !glows(&st.mat(n))).collect();
    m.tri_mat.iter().map(|k| ok[*k as usize]).collect()
}

pub fn alone(st: &Stage, id: &str) -> usize {
    let (m, keep) = (&st.objs[id].mesh, solid(st, &st.objs[id].mesh));
    let left: BTreeSet<u16> = m.tri_mat.iter().zip(&keep).filter(|x| !x.1).map(|x| *x.0).collect();
    let sides = st.objs[id].places().iter().map(|x| x.det() < 0.0).collect::<BTreeSet<_>>().len();
    (left.len() + keep.contains(&true) as usize) * sides
}

fn tiled(st: &Stage, m: &Mesh) -> bool {
    let tex: Vec<bool> = m.mats.iter().map(|n| { let t = st.mat(n); t.base_tex.is_some() || t.normal_tex.is_some() || t.data_tex.is_some() }).collect();
    m.tri_mat.iter().any(|k| tex[*k as usize]) && crate::glb_bake::overlaps(m, &|t| tex[m.tri_mat[t] as usize])
}

pub fn manner(st: &Stage, id: &str) -> (bool, bool) {
    let o = &st.objs[id];
    let tiled = tiled(st, &o.mesh);
    let rigged = o.mesh.skinned() || !o.mesh.morphs.is_empty() || o.rig.is_some();
    (!rigged && !tiled && o.mesh.nt() > 4000 && solid(st, &o.mesh).iter().all(|x| *x) && !crate::thin::leafy(&o.mesh), tiled)
}

fn settle(st: &mut Stage, name: &str) {
    let mut m = st.mat(name);
    let even = |t: &Option<String>| -> Option<[u8; 4]> {
        let px = &st.texs.get(t.as_deref()?)?.px;
        let (lo, hi) = px.chunks_exact(4).fold(([255u8; 4], [0u8; 4]), |(a, b), p| ([0, 1, 2, 3].map(|k| a[k].min(p[k])), [0, 1, 2, 3].map(|k| b[k].max(p[k]))));
        (0..4).all(|k| hi[k] - lo[k] <= 4).then(|| [0, 1, 2, 3].map(|k| ((hi[k] as u16 + lo[k] as u16) / 2) as u8))
    };
    let (base, normal) = (even(&m.base_tex), even(&m.normal_tex));
    if let Some(c) = base {
        m.base = [crate::color::to_linear(c[0]), crate::color::to_linear(c[1]), crate::color::to_linear(c[2]), 1.0];
        m.base_tex = None;
    }
    if normal.is_some() {
        m.normal_tex = None;
    }
    st.mats.insert(name.to_string(), m);
}

fn calm(st: &mut Stage, m: &Mesh, size: u32) {
    let mut sums = vec![(0f64, 0f64); m.mats.len()];
    for t in 0..m.nt() {
        let (v, s) = (m.tri(t).map(|i| m.uv[i]), &mut sums[m.tri_mat[t] as usize]);
        s.0 += len(m.face_normal(t)) as f64;
        s.1 += ((v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[1][1] - v[0][1]) * (v[2][0] - v[0][0])).abs() as f64;
    }
    let want = size as f64 * 0.8 / sums.iter().map(|s| s.0 * 0.5).sum::<f64>().max(1e-12).sqrt();
    for (n, (area, flat)) in m.mats.iter().zip(sums).filter(|x| x.1.0 > 0.0) {
        let mut mat = st.mat(n);
        let mut any = false;
        for slot in [&mut mat.base_tex, &mut mat.normal_tex, &mut mat.data_tex, &mut mat.emit_tex, &mut mat.ao_tex] {
            let Some(t) = slot.as_ref().and_then(|t| st.texs.get(t)).cloned() else { continue };
            let level = ((flat / area).sqrt() * t.w.max(t.h) as f64 / want).log2().round().clamp(0.0, 8.0) as u32;
            if level > 0 {
                let name = format!("{}~{level}", slot.as_deref().unwrap_or_default());
                st.texs.insert(name.clone(), crate::mip::small(&t, level));
                (*slot, any) = (Some(name), true);
            }
        }
        if any {
            st.mats.insert(n.clone(), mat);
        }
    }
}

fn bake(st: &Stage, out: &mut Stage, id: &str, low: &Mesh, eps: f32, size: u32) {
    let src = &st.objs[id];
    let (mut hi, mut core, mut rest) = (src.mesh.clone(), low.clone(), low.clone());
    hi.keep_tris(&solid(st, &src.mesh));
    let keep = solid(st, low);
    core.keep_tris(&keep);
    rest.keep_tris(&keep.iter().map(|x| !x).collect::<Vec<_>>());
    let (pos, tris) = crate::unwrap::to_positions(&core, 0.0);
    let mut low = crate::unwrap::from_positions(&pos, &tris, id, 70.0);
    low = crate::fastuv::atlas(&low, false, size, 4, 75.0).mesh;
    let place = src.places().into_iter().find(|x| x.det() > 0.0).unwrap_or(Xf::ID);
    let main = { let mut a: BTreeMap<u16, f64> = BTreeMap::new(); (0..hi.nt()).for_each(|t| *a.entry(hi.tri_mat[t]).or_default() += len(hi.face_normal(t)) as f64); a.into_iter().max_by(|x, y| x.1.total_cmp(&y.1)).map_or(0, |x| x.0 as usize) };
    let mat = st.mat(&hi.mats[main]);
    let mut world = low.clone();
    hi.transform(place);
    world.transform(place);
    let (lo, up) = world.bounds();
    let reach = (eps * 3.0).clamp(dist(lo, up) * 0.002, dist(lo, up) * 0.03);
    let mut one = Stage { mats: st.mats.clone(), texs: st.texs.clone(), ..Stage::default() };
    calm(&mut one, &hi, size);
    one.objs.insert(id.to_string(), Obj::new(hi));
    let b = crate::bake::bake(&crate::scene::RScene::build(&one, &[id.to_string()], &BTreeMap::new()), &world, &crate::bake::Opts { size, pad: 6, reach });
    let mut name = id.to_string();
    while st.mats.contains_key(&name) || out.mats.contains_key(&name) {
        name.push_str(".low");
    }
    crate::cmd_clean::attach(out, &name, &mat, b, crate::cmd_clean::closed(&low));
    settle(out, &name);
    low.mats = vec![name];
    low.tri_mat.fill(0);
    if rest.nt() > 0 {
        low.append(&rest, Xf::ID);
    }
    out.objs.insert(id.to_string(), Obj { mesh: low, ..src.clone() });
}

fn held(st: &Stage, id: &str) -> u32 {
    let o = &st.objs[id];
    if o.mesh.mats.iter().any(|m| !st.mat(m).layers().is_empty()) {
        return 4096;
    }
    crate::budget_tex::used(st, &[id.to_string()]).keys().map(|t| st.texs[t].w.max(st.texs[t].h)).max().unwrap_or(0)
}

pub struct Parts<'a> {
    pub raw: &'a Stage,
    pub joined: &'a Stage,
    pub groups: &'a [Group],
    pub solid: &'a BTreeSet<String>,
}

fn boards(st: &Stage, out: &mut Stage, id: &str, px: f64) -> Result<(), ApiError> {
    let src = &st.objs[id];
    let mut one = Stage { mats: st.mats.clone(), texs: st.texs.clone(), tiles: st.tiles.clone(), ..Stage::default() };
    one.objs.insert(id.to_string(), Obj::new(src.mesh.clone()));
    let mut name = format!("{id}.board");
    while st.mats.contains_key(&name) || out.mats.contains_key(&name) {
        name.push('+');
    }
    let side = if px > 2e7 { 512 } else { 256 };
    let from = ["az0el0", "az60el0", "az120el0", "top"];
    let shot = crate::cmd_card::shoot(&mut one, &json!({"into": name, "size": side, "cols": 2, "margin": 4, "cut": 0.35, "maps": side, "cells": from.map(|f| json!({"ids": id, "from": f}))}))?;
    let (lo, hi) = src.mesh.bounds();
    let mut m = Mesh::new();
    let k = m.mat(&name);
    let v3 = |v: &Value| [0, 1, 2].map(|i| v[i].as_f64().unwrap_or(0.0) as f32);
    for (c, f) in shot["cells"].as_array().into_iter().flatten().zip(from) {
        let (mut at, right, up, uv) = (v3(&c["at"]), v3(&c["right"]), v3(&c["up"]), &c["uv"]);
        if f == "top" {
            at[1] = lo[1] + (hi[1] - lo[1]) * 0.36;
        }
        let n = cross(right, up);
        let n = if n[1].abs() > 0.5 { Y } else { norm(lerp(n, Y, 0.35)) };
        let half = [0, 1].map(|i| c["size"][i].as_f64().unwrap_or(0.0) as f32 * 0.5);
        let q = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0f32]].map(|s| {
            let u = [0, 1].map(|i| { let (a, b) = (uv[i].as_f64().unwrap_or(0.0) as f32, uv[i + 2].as_f64().unwrap_or(1.0) as f32); a + (b - a) * (0.5 + 0.5 * if i == 0 { s[0] } else { -s[1] }) });
            m.push(madd(madd(at, right, half[0] * s[0]), up, half[1] * s[1]), n, u, [255; 4])
        });
        let flip = dot(cross(sub(m.pos[q[1] as usize], m.pos[q[0] as usize]), sub(m.pos[q[2] as usize], m.pos[q[0] as usize])), n) < 0.0;
        for t in [[0, 1, 2], [0, 2, 3]] {
            let t = t.map(|i: usize| q[i]);
            if flip { m.push_tri(t[0], t[2], t[1], k) } else { m.push_tri(t[0], t[1], t[2], k) }
        }
    }
    for t in [Some(name.clone()), one.mat(&name).normal_tex, one.mat(&name).data_tex].into_iter().flatten() {
        if let Some(x) = one.texs.get(&t) {
            out.texs.insert(t, x.clone());
        }
    }
    out.mats.insert(name.clone(), one.mat(&name));
    out.objs.insert(id.to_string(), Obj { mesh: m, ..src.clone() });
    Ok(())
}

pub fn shape(p: &Parts, l: &mut Ladder, aim: f64, px: f64) -> Result<(Stage, usize), ApiError> {
    l.down(aim);
    let st = p.joined;
    let mut out = crate::budget::husk(st);
    let of: BTreeMap<&String, usize> = l.items.iter().enumerate().map(|(i, x)| (&x.id, i)).collect();
    let mut heavy: Vec<(&String, Mesh, f32)> = Vec::new();
    for g in p.groups {
        let mut low = Mesh::new();
        for (r, i) in g.set.iter().map(|i| (l.items[of[i]].shaped(), i)) {
            p.raw.objs[i].places().into_iter().for_each(|x| low.append(&r, x));
        }
        if p.solid.contains(&g.name) {
            heavy.push((&g.name, low, l.error()));
        } else {
            out.objs.insert(g.name.clone(), Obj { mesh: low, ..st.objs[&g.name].clone() });
        }
    }
    let grouped: BTreeSet<&String> = p.groups.iter().flat_map(|g| &g.set).collect();
    for x in l.items.iter().filter(|x| !grouped.contains(&x.id)) {
        let o = &p.raw.objs[&x.id];
        if x.boards() {
            boards(p.raw, &mut out, &x.id, px)?;
            continue;
        }
        let mut mesh = x.shaped();
        if x.bakes && (p.solid.contains(&x.id) || mesh.nt() * 2 < x.was) {
            heavy.push((&x.id, mesh, l.error()));
            continue;
        }
        if mesh.nt() < o.mesh.nt() && crate::carry::worth(&o.mesh) {
            crate::carry::carry(&o.mesh, &mut mesh, &crate::carry::What { uv2: false, ..Default::default() });
        }
        out.objs.insert(x.id.clone(), Obj { mesh, ..o.clone() });
    }
    let size = |id: &String, m: &Mesh| (area(m) * st.objs[id].places().iter().map(|x| (len(x.x) as f64).powi(2)).fold(0.0, f64::max)).max(1e-9).sqrt();
    let whole: f64 = heavy.iter().map(|h| size(h.0, &h.1)).sum::<f64>().max(1e-9);
    for (id, low, eps) in &heavy {
        let edge = (px / 3.0 * size(id, low) / whole).sqrt();
        let most = (((st.objs[*id].mesh.nt() as f64).sqrt() * 8.0 / 256.0).ceil() as u32 * 256).max(held(st, id)).clamp(256, crate::wear_size::most(st));
        bake(st, &mut out, id, low, *eps, (((edge / 256.0).round() as u32) * 256).clamp(256, most));
    }
    Ok((out, heavy.len()))
}
