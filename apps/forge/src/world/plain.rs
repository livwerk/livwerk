use super::kind::average;
use crate::stage::{Alpha, Mat, Tex};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::sync::Arc;

const MANY: usize = 10;
const KEEP: usize = 6;
const LARGE: f32 = 0.03;

fn finish(m: &Mat, texs: &BTreeMap<String, Arc<Tex>>) -> [f32; 2] {
    let own = [m.num("surf.rough"), m.num("surf.metal")];
    let Some(t) = m.data_tex.as_ref().and_then(|t| texs.get(t)) else { return own };
    let step = (t.px.len() / 4 / 4096).max(1);
    let (sum, n) = t.px.chunks_exact(4).step_by(step).fold(([0u64; 2], 0u64), |(s, n), p| {
        let d = engine_assets::datamap::to_mr([p[0], p[1], p[2], p[3]]);
        ([s[0] + d[1] as u64, s[1] + d[2] as u64], n + 1)
    });
    let mean = sum.map(|s| s as f32 / n.max(1) as f32 / 255.0);
    [if m.num("surf.rough_map") > 0.5 { mean[0] } else { own[0] * mean[0] }, own[1] * mean[1]]
}

fn simple(m: &Mat, [rough, metal]: [f32; 2]) -> Mat {
    let clear = m.alpha != Alpha::Opaque || m.num("surf.transmit") > 0.0;
    let mut out = if clear { m.clone() } else { Mat { kind: m.kind.clone(), two_sided: m.two_sided, ..Mat::default() } };
    (out.base_tex, out.normal_tex, out.data_tex, out.emit_tex, out.ao_tex, out.recipe) = Default::default();
    out.base = [1.0, 1.0, 1.0, m.base[3]];
    let glow = m.rgb("surf.emit_rgb");
    let even = |v: f32, k: f32| (v * k).round() / k;
    let _ = (out.set("surf.rough", &[even(rough, 6.0).max(0.05)]), out.set("surf.metal", &[even(metal, 3.0)]), out.set("surf.rough_map", &[0.0]), out.set("surf.emit_rgb", &glow));
    out
}

pub fn fewer(mats: &mut BTreeMap<String, Mat>, texs: &mut BTreeMap<String, Arc<Tex>>, meshes: &mut [&mut Mesh]) {
    if mats.len() <= MANY {
        return;
    }
    let mut area: BTreeMap<String, f32> = BTreeMap::new();
    for m in meshes.iter() {
        for t in 0..m.nt() {
            *area.entry(m.mats[m.tri_mat[t] as usize].clone()).or_default() += len(m.face_normal(t));
        }
    }
    let all: f32 = area.values().sum::<f32>().max(1e-9);
    let mut order: Vec<(&String, f32)> = area.iter().map(|(n, a)| (n, a / all)).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let kept = |n: &str, share: f32, k: usize| k < KEEP && share > LARGE || matches!(mats.get(n).map(|m| &m.alpha), Some(Alpha::Mask(_)));
    let mut to: BTreeMap<String, (String, V3)> = BTreeMap::new();
    let mut made = BTreeMap::new();
    for (k, (n, share)) in order.iter().enumerate() {
        let Some(m) = mats.get(*n).filter(|_| !kept(n, *share, k)) else { continue };
        let s = simple(m, finish(m, texs));
        let id = format!("p{:012x}", crate::shelf::Digest::digest(&s) as u64 >> 16);
        to.insert((*n).clone(), (id.clone(), average(m, texs).map(|x| x.clamp(0.0, 1.0))));
        made.insert(id, s);
    }
    for m in meshes.iter_mut() {
        let own: Vec<Option<(String, V3)>> = m.mats.iter().map(|n| to.get(n).cloned()).collect();
        let mut done = vec![false; m.nv()];
        for t in 0..m.nt() {
            let Some((_, tint)) = &own[m.tri_mat[t] as usize] else { continue };
            for i in m.tri(t) {
                if !core::mem::replace(&mut done[i], true) {
                    (0..3).for_each(|c| m.col[i][c] = (m.col[i][c] as f32 * tint[c] + 0.5) as u8);
                }
            }
        }
        let mut out = Mesh::new();
        let mut from = m.clone();
        from.mats = own.iter().zip(&m.mats).map(|(o, n)| o.as_ref().map_or(n.clone(), |o| o.0.clone())).collect();
        out.append(&from, Xf::ID);
        **m = out;
    }
    mats.retain(|n, _| !to.contains_key(n));
    mats.extend(made);
    let used: Vec<&String> = mats.values().flat_map(|m| [&m.base_tex, &m.normal_tex, &m.data_tex, &m.emit_tex, &m.ao_tex]).flatten().collect();
    texs.retain(|n, _| used.contains(&n));
}
