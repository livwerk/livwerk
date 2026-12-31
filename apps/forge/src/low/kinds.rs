use crate::stage::{Alpha, Mat, Stage};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::sync::Arc;

pub fn glows(st: &Stage, m: &Mesh) -> bool {
    m.mats.iter().any(|n| {
        let m = st.mat(n);
        m.alpha != Alpha::Opaque || m.emit_tex.is_some() || m.num("surf.emit") > 0.0 || m.rgb("surf.emit_rgb").iter().any(|x| *x > 0.0) || m.num("surf.transmit") > 0.0
    })
}

fn dense(m: &Mesh, k: u16) -> f64 {
    let (mut area, mut flat) = (0f64, 0f64);
    for t in (0..m.nt()).filter(|t| m.tri_mat[*t] == k) {
        let v = m.tri(t).map(|i| m.uv[i]);
        area += len(m.face_normal(t)) as f64;
        flat += ((v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[1][1] - v[0][1]) * (v[2][0] - v[0][0])).abs() as f64;
    }
    if area > 0.0 { (flat / area).sqrt() } else { 0.0 }
}

fn wave(t: &crate::stage::Tex, rgb: bool) -> f32 {
    let px: Vec<f32> = t.px.chunks_exact(4).step_by((t.px.len() / 4 / 60_000).max(1)).map(|p| if rgb { (p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11) / 255.0 } else { ((p[0] as f32 - 128.0).hypot(p[1] as f32 - 128.0)) / 127.0 }).collect();
    let n = px.len().max(1) as f32;
    if rgb {
        let mid = px.iter().sum::<f32>() / n;
        (px.iter().map(|x| (x - mid).powi(2)).sum::<f32>() / n).sqrt()
    } else {
        (px.iter().map(|x| x * x).sum::<f32>() / n).sqrt()
    }
}

fn level(t: &crate::stage::Tex, uv: f64, texel: f32) -> u32 {
    (uv * t.w.max(t.h) as f64 * texel as f64).log2().round().clamp(0.0, 9.0) as u32
}

pub fn fine(st: &Stage, m: &Mesh, texel: f32) -> bool {
    let (mut all, mut lost) = (0f64, 0f64);
    let mut area = vec![0f64; m.mats.len()];
    (0..m.nt()).for_each(|t| area[m.tri_mat[t] as usize] += len(m.face_normal(t)) as f64);
    for (k, n) in m.mats.iter().enumerate().filter(|x| area[x.0] > 0.0) {
        all += area[k];
        let (mat, uv) = (st.mat(n), dense(m, k as u16));
        let gone = |t: &Option<String>, rgb: bool| t.as_ref().and_then(|t| st.texs.get(t)).map_or(0.0, |t| wave(t, rgb) - wave(&crate::mip::small(t, level(t, uv, texel)), rgb));
        if mat.num("surf.aniso") > 0.0 && mat.base_tex.is_some() || gone(&mat.base_tex, true) > 0.05 {
            lost += area[k];
        }
    }
    lost > all * 0.5
}

fn mend(st: &mut Stage, mat: &mut Mat) -> bool {
    let Some(b) = mat.base_tex.as_ref().and_then(|t| st.texs.get(t)).filter(|_| mat.alpha == Alpha::Opaque).cloned() else { return false };
    let on: Vec<bool> = b.px.chunks_exact(4).map(|p| p[3] > 0).collect();
    if b.w != b.h || on.iter().all(|x| *x) || !on.iter().any(|x| *x) {
        return false;
    }
    let (from, _) = super::cast::spread(&on, b.w as usize);
    for slot in [&mut mat.base_tex, &mut mat.normal_tex, &mut mat.data_tex] {
        let Some(t) = slot.as_ref().and_then(|t| st.texs.get(t)).filter(|t| (t.w, t.h) == (b.w, b.h)) else { continue };
        let mut t = t.as_ref().clone();
        for i in (0..on.len()).filter(|i| !on[*i]) {
            let j = from[i] as usize * 4;
            (0..4).for_each(|k| t.px[i * 4 + k] = t.px[j + k]);
        }
        let name = format!("{}~满", slot.as_deref().unwrap_or_default());
        st.texs.insert(name.clone(), Arc::new(t));
        *slot = Some(name);
    }
    true
}

pub fn soft(st: &mut Stage, m: &Mesh, texel: f32) {
    for (k, n) in m.mats.iter().enumerate() {
        let uv = dense(m, k as u16);
        let mut mat = st.mat(n);
        let mut any = mend(st, &mut mat);
        for slot in [&mut mat.base_tex, &mut mat.normal_tex, &mut mat.data_tex, &mut mat.ao_tex] {
            let Some(t) = slot.as_ref().and_then(|t| st.texs.get(t)).cloned() else { continue };
            let l = level(&t, uv, texel * 0.6);
            if l > 0 {
                let name = format!("{}~{l}", slot.as_deref().unwrap_or_default());
                st.texs.insert(name.clone(), crate::mip::small(&t, l));
                (*slot, any) = (Some(name), true);
            }
        }
        if any {
            st.mats.insert(n.clone(), mat);
        }
    }
}

pub struct Tones(Vec<Option<Arc<crate::stage::Tex>>>);

impl Tones {
    pub fn of(st: &Stage, m: &Mesh) -> Tones {
        Tones(m.mats.iter().enumerate().map(|(k, n)| {
            let mat = st.mat(n);
            let t = mat.base_tex.as_ref().and_then(|t| st.texs.get(t))?;
            Some(crate::mip::small(t, level(t, dense(m, k as u16), 0.006)))
        }).collect())
    }

    pub fn at(&self, k: u16, uv: [V2; 3], w: [f32; 3]) -> f32 {
        let Some(t) = &self.0[k as usize] else { return 0.0 };
        let [u, v] = [0, 1].map(|k| uv[0][k] * w[0] + uv[1][k] * w[1] + uv[2][k] * w[2]);
        let (x, y) = (((u - u.floor()) * t.w as f32) as usize % t.w as usize, ((v - v.floor()) * t.h as f32) as usize % t.h as usize);
        let p = &t.px[(y * t.w as usize + x) * 4..];
        (p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11) / 255.0
    }
}

const BAKED: [&str; 14] = ["surf.rough", "surf.rough_map", "surf.metal", "surf.normal", "surf.cavity", "surf.orm", "surf.coat", "surf.coat_rough", "surf.coat_map", "surf.aniso", "surf.aniso_map", "surf.aniso_turn", "surf.emit", "surf.emit_rgb"];

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Finish {
    coat: f32,
    coat_rough: f32,
    wire: f32,
    both: bool,
    kind: String,
    more: BTreeMap<String, Vec<f32>>,
}

impl Finish {
    fn of(st: &Stage, name: &str) -> Finish {
        let m = st.mat(name);
        let step = |x: f32| (x * 1000.0).round() / 1000.0;
        let coat = step(m.num("surf.coat"));
        let more = m.params.iter().filter(|p| !BAKED.contains(&p.0.as_str()) && !(p.0 == "surf.tint" && m.kind != "skin")).map(|(k, v)| (k.clone(), if k.starts_with("surf.sheen") { v.iter().map(|x| step(*x)).collect() } else { v.clone() })).collect();
        Finish { coat, coat_rough: if coat > 0.0 { step(m.num("surf.coat_rough")) } else { 0.0 }, wire: step(m.num("surf.aniso")), both: m.two_sided, kind: m.kind.clone(), more }
    }

    pub fn off(&self, o: &Finish) -> f32 {
        let known = |k: &str| if k == "spec.strength" { 1.0 } else { 0.0 };
        let more: f32 = self.more.keys().chain(o.more.keys().filter(|k| !self.more.contains_key(*k))).map(|k| {
            let at = |f: &Finish, i: usize| f.more.get(k).map_or(known(k), |v| v.get(i).copied().unwrap_or(0.0));
            let n = self.more.get(k).map_or(0, Vec::len).max(o.more.get(k).map_or(0, Vec::len));
            let far = (0..n).map(|i| (at(self, i) - at(o, i)).abs()).fold(0f32, f32::max);
            match k.as_str() { "surf.sheen" => far * 6.0, "surf.sheen_rough" => far * 0.5, "surf.coat_even" => far * 0.5, _ if far > 1e-4 => APART, _ => 0.0 }
        }).sum();
        (self.coat - o.coat).abs() * 2.0 + (self.coat_rough - o.coat_rough).abs() + (self.wire - o.wire).abs() * 3.0 + if self.both != o.both || self.kind != o.kind { APART } else { 0.0 } + more
    }
}

const APART: f32 = 5.0;

pub fn both(st: &Stage, m: &Mesh) -> bool {
    m.mats.iter().any(|n| st.mat(n).two_sided)
}

pub fn under(hi: &Mesh, m: &Mesh) -> Vec<u16> {
    let first = hi.tri_mat.first().copied().unwrap_or(0);
    if hi.tri_mat.iter().all(|k| *k == first) {
        return vec![first; m.nt()];
    }
    let (tree, far) = (crate::ray::Bvh::build(&(0..hi.nt()).map(|t| hi.tri_pos(t)).collect::<Vec<_>>()), super::melt::size(hi));
    (0..m.nt()).map(|t| { let p = m.tri_pos(t); tree.nearest(mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0), far).map_or(first, |h| hi.tri_mat[h.0 as usize]) }).collect()
}

pub fn tints(st: &Stage, m: &Mesh) -> Vec<[f32; 5]> {
    let mean = |t: &Option<String>| t.as_ref().and_then(|t| st.texs.get(t)).map(|t| {
        let n = t.px.len() / 4;
        let step = (n / 4096).max(1);
        let s = t.px.chunks_exact(4).step_by(step).fold([0f32; 5], |s, p| [s[0] + p[0] as f32, s[1] + p[1] as f32, s[2] + p[2] as f32, s[3] + p[3] as f32, s[4] + 255.0]);
        [0, 1, 2, 3].map(|k| s[k] / s[4].max(1.0))
    });
    m.mats.iter().map(|n| {
        let mat = st.mat(n);
        let (c, d) = (mean(&mat.base_tex).unwrap_or([1.0; 4]), mean(&mat.data_tex));
        let c = [0, 1, 2].map(|k| crate::color::to_byte(mat.base[k]) as f32 / 255.0 * c[k]);
        let rough = d.filter(|_| mat.num("surf.rough_map") > 0.5).map_or(mat.num("surf.rough"), |d| d[0]);
        [c[0], c[1], c[2], rough * 0.3, mat.num("surf.metal") * d.map_or(1.0, |d| d[3]) * 0.15]
    }).collect()
}

pub fn finishes(st: &Stage, list: &[(&Mesh, &Mesh)], under: &[Vec<u16>], most: usize) -> (Vec<Finish>, Vec<Vec<u16>>) {
    let picked: Vec<Vec<Finish>> = list.iter().zip(under).map(|((hi, _), u)| { let own: Vec<Finish> = hi.mats.iter().map(|n| Finish::of(st, n)).collect(); u.iter().map(|k| own[*k as usize].clone()).collect() }).collect();
    let mut all: Vec<(Finish, f32)> = Vec::new();
    for (l, (_, m)) in picked.iter().zip(list) {
        for (t, f) in l.iter().enumerate() {
            let a = len(m.face_normal(t));
            match all.iter_mut().find(|x| x.0 == *f) {
                Some(x) => x.1 += a,
                None => all.push((f.clone(), a)),
            }
        }
    }
    let near = |f: &Finish, l: &[(Finish, f32)]| (0..l.len()).min_by(|a, b| l[*a].0.off(f).total_cmp(&l[*b].0.off(f))).unwrap_or(0);
    while all.len() > 1 {
        let (i, off) = (0..all.len()).map(|i| (i, (0..all.len()).filter(|j| *j != i && all[*j].1 >= all[i].1).map(|j| all[i].0.off(&all[j].0)).fold(f32::MAX, f32::min))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f32::MAX));
        if off > 0.16 && all.len() <= most || off >= APART {
            break;
        }
        let (f, a) = all.swap_remove(i);
        let k = near(&f, &all);
        all[k].1 += a;
    }
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    let of = picked.iter().map(|l| l.iter().map(|f| near(f, &all) as u16).collect()).collect();
    (all.into_iter().map(|x| x.0).collect(), of)
}

pub fn made(name: &str, f: &Finish) -> Mat {
    let mut m = Mat { kind: f.kind.clone(), params: f.more.clone(), base: [1.0; 4], base_tex: Some(format!("{name}.base")), normal_tex: Some(format!("{name}.normal")), data_tex: Some(format!("{name}.data")), two_sided: f.both, ..Mat::default() };
    for (k, v) in [("surf.normal", 1.0), ("surf.rough_map", 1.0), ("surf.metal", 1.0)] {
        m.put(k, v);
    }
    if f.coat > 0.0 {
        m.put("surf.coat", f.coat);
        m.put("surf.coat_rough", f.coat_rough);
    }
    if f.wire > 0.0 {
        m.put("surf.aniso", f.wire);
        m.put("surf.aniso_map", 1.0);
    }
    m
}
