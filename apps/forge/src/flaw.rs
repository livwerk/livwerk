use crate::audit::Issue;
use crate::solid::Memo;
use crate::digest::{Hash, Sink};
use crate::space::{World, bare};
use crate::stage::Stage;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Default)]
struct Found {
    pull: (f32, f32, V3, f32),
    rough: (f32, V3, f32),
}

static FOUND: Memo<Found> = Memo::new();

pub fn trim() {
    FOUND.trim(2);
}

pub(crate) fn textured(m: &crate::stage::Mat) -> bool {
    !m.params.contains_key("stock.on") && (m.base_tex.is_some() || m.normal_tex.is_some())
}

fn pull(m: &Mesh, worn: &[bool]) -> (f32, f32, V3, f32) {
    let mut sets: Vec<Vec<(f32, f32, f32, usize)>> = vec![Vec::new(); worn.len()];
    for t in (0..m.nt()).filter(|t| worn[m.tri_mat[*t] as usize]) {
        let l = &mut sets[m.tri_mat[t] as usize];
        let (p, v) = (m.tri_pos(t), m.tri(t));
        let uv = v.map(|i| m.uv[i]);
        let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
        let area = len(cross(e1, e2)) * 0.5;
        let (a, b, c, d) = (uv[1][0] - uv[0][0], uv[1][1] - uv[0][1], uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]);
        let det = a * d - b * c;
        if area < 1e-12 {
            continue;
        }
        if det.abs() < 1e-14 {
            l.push((area, 0.0, f32::INFINITY, t));
            continue;
        }
        let (u, w) = (mul(sub(mul(e1, d), mul(e2, b)), 1.0 / det), mul(sub(mul(e2, a), mul(e1, c)), 1.0 / det));
        let (x, y, z) = (dot(u, u), dot(u, w), dot(w, w));
        let (h, q) = ((x + z) * 0.5, fm::sqrtf(((x - z) * 0.5).powi(2) + y * y));
        let (big, small) = (fm::sqrtf(h + q), fm::sqrtf((h - q).max(0.0)));
        l.push((area, fm::sqrtf(big * small), big / small.max(1e-9), t));
    }
    let all: f32 = sets.iter().flatten().map(|x| x.0).sum();
    let (mut share, mut worst) = (0.0, None::<(f32, f32, usize)>);
    for l in sets.iter().filter(|l| l.len() > 1) {
        let mut order: Vec<(f32, f32)> = l.iter().filter(|x| x.1 > 0.0).map(|x| (x.1, x.0)).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (half, mut run) = (l.iter().map(|x| x.0).sum::<f32>() * 0.5, 0.0);
        let mid = order.iter().find(|x| { run += x.1; run >= half }).map_or(1.0, |x| x.0);
        let mut lean: Vec<f32> = l.iter().map(|x| x.2).collect();
        lean.sort_by(f32::total_cmp);
        let lean = lean[lean.len() / 2].min(1e6);
        for x in l.iter().filter(|x| x.2 > lean * 4.0 || x.1 > mid * 4.0 || x.1 < mid / 4.0) {
            share += x.0 / all;
            if worst.is_none_or(|w| x.0 > w.0) {
                worst = Some((x.0, (x.2 / lean).min(99.0).max(x.1 / mid).max(mid / x.1.max(mid * 0.01)), x.3));
            }
        }
    }
    let Some((area, by, t)) = worst else { return Default::default() };
    let p = m.tri_pos(t);
    (share, by, mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0), fm::sqrtf(area))
}

fn rough(m: &Mesh) -> (f32, V3, f32) {
    let w = topo::weld(&m.pos, 1e-6);
    let hs = topo::halves(&m.idx, &w.class);
    let near = topo::neighbors(m.nt(), &hs);
    let face = |t: usize| { let p = m.tri_pos(t); cross(sub(p[1], p[0]), sub(p[2], p[0])) };
    let mut sizes: Vec<(f32, usize)> = Vec::new();
    let mut all = 0f32;
    for t in 0..m.nt() {
        let n = face(t);
        let area = len(n) * 0.5;
        all += area;
        let bent = near[t].iter().filter(|j| **j != u32::MAX).filter(|j| { let o = face(**j as usize); let c = dot(norm_or(n, Y), norm_or(o, Y)); c < 0.9985 && c > 0.64 && len(o) > area * 0.4 }).count();
        if bent >= 2 {
            sizes.push((area, t));
        }
    }
    sizes.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut run = 0.0;
    let Some(x) = sizes.iter().find(|x| { run += x.0; run >= all * 0.5 }) else { return Default::default() };
    let p = m.tri_pos(x.1);
    (fm::sqrtf(x.0), mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0), fm::sqrtf(all))
}

pub fn flaws(w: &World, st: &Stage) -> Vec<Issue> {
    let mut out = Vec::new();
    let diag = dist(w.lo, w.hi);
    let mut first: HashMap<u32, u32> = HashMap::new();
    w.nodes.iter().enumerate().for_each(|(i, n)| drop(first.entry(n.id).or_insert(i as u32)));
    let two = |id: &str| st.objs.peek(id).is_some_and(|o| o.mesh.mats.iter().all(|m| st.mats.peek(m).is_some_and(|m| m.two_sided)));
    let mut over: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (i, n) in w.nodes.iter().enumerate().filter(|(_, n)| n.put.s.closed && n.put.s.vol < -1e-9 && !two(&w.ids[n.id as usize])) {
        over.entry(n.name).or_default().push(i as u32);
    }
    for (n, l) in over {
        let (lo, hi) = crate::ask::span(w, &l);
        let name = &w.names[n as usize];
        out.push(Issue { kind: "Inverted faces", who: vec![name.clone()], text: format!("Faces of {name} point inward and are invisible from outside. Reverse the triangle winding"), at: mul(add(lo, hi), 0.5), reach: dist(lo, hi) * 0.6, weight: 55.0, hot: [l, Vec::new()], ..Default::default() });
    }
    let list: Vec<(u32, u32)> = { let mut l: Vec<_> = first.into_iter().collect(); l.sort(); l };
    let got = crate::par::rows(list.len() as u32, &|k| {
        let id = &w.ids[list[k as usize].0 as usize];
        let o = st.objs.peek(id)?;
        let worn: Vec<bool> = o.mesh.mats.iter().map(|m| st.mats.peek(m).is_some_and(textured)).collect();
        let check = worn.contains(&true) && !st.scans.contains(id);
        let mut key = Hash::default();
        key.bytes(&st.objs.digest_of(id)?.to_le_bytes());
        key.word(check as u32);
        if check {
            worn.iter().for_each(|x| key.word(*x as u32));
        }
        Some(FOUND.of(key.end(), || Found { pull: if check { pull(&o.mesh, &worn) } else { Default::default() }, rough: if o.mesh.nt() < 40_000 { rough(&o.mesh) } else { Default::default() } }))
    });
    for ((_, i), f) in list.iter().zip(got).filter_map(|(a, f)| Some((a, f?))) {
        let (n, name) = (&w.nodes[*i as usize], w.name(*i as usize).to_string());
        let own: Vec<u32> = (0..w.nodes.len() as u32).skip(*i as usize).take_while(|j| w.nodes[*j as usize].id == n.id && w.nodes[*j as usize].nth == n.nth).collect();
        let k = len(n.put.x.x);
        let place = st.objs.peek(&w.ids[n.id as usize]).map_or(Xf::ID, |o| o.places()[0]);
        let shown = if own.len() > 1 && w.nodes[own[own.len() - 1] as usize].name != n.name { w.sum(&own) } else { name };
        if f.pull.0 > 0.15 {
            out.push(Issue { kind: "Texture distortion", who: vec![shown.clone()], text: format!("{shown}: uneven texture stretch on {:.0}% of faces, up to {:.0}×", f.pull.0 * 100.0, f.pull.1), at: place.point(f.pull.2), reach: (f.pull.3 * k * 2.5).max(n.put.size() * 0.1), weight: 25.0 + f.pull.0, hot: [own.clone(), Vec::new()], ..Default::default() });
        }
        if f.rough.0 * k / diag * 1080.0 > 34.0 && f.rough.0 > f.rough.2 * 0.012 {
            out.push(Issue { kind: "Coarse mesh", who: vec![shown.clone()], text: format!("{shown} has a face {} across. Subdivide or add relief to reduce visible facets", crate::audit::cm(f.rough.0 * k)), at: place.point(f.rough.1), reach: f.rough.0 * k * 4.0, weight: 20.0, hot: [own, Vec::new()], ..Default::default() });
        }
    }
    let mut same: BTreeMap<String, Vec<(f32, u32)>> = BTreeMap::new();
    let mut box_of: BTreeMap<u32, (V3, V3, u32)> = BTreeMap::new();
    for (i, n) in w.nodes.iter().enumerate() {
        box_of.entry(n.name).and_modify(|b| *b = (vmin(b.0, n.put.lo), vmax(b.1, n.put.hi), b.2)).or_insert((n.put.lo, n.put.hi, i as u32));
    }
    for (n, (lo, hi, i)) in &box_of {
        same.entry(w.names[*n as usize].split('.').map(bare).collect::<Vec<_>>().join(".")).or_default().push((dist(*lo, *hi), *i));
    }
    for (plain, mut l) in same.into_iter().filter(|x| x.1.len() >= 4) {
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mid = l[l.len() / 2].0.max(1e-6);
        let half = l.len() / 2;
        for ((s, i), side) in [(l[0], &l[..=half]), (l[l.len() - 1], &l[half..])] {
            let (k, jump) = (s / mid, side.windows(2).any(|p| p[1].0 > p[0].0 * 1.8));
            if jump && !(0.28..=3.5).contains(&k) {
                let (p, name) = (&w.nodes[i as usize].put, w.name(i as usize).to_string());
                out.push(Issue { kind: "Unexpected scale", who: vec![name.clone()], text: format!("{name} compared with other {plain}: {} by a factor of {:.1}", if k > 1.0 { "larger" } else { "smaller" }, if k > 1.0 { k } else { 1.0 / k }), at: p.mid(), reach: s.max(mid) * 0.6, weight: 22.0, hot: [vec![i], Vec::new()], ..Default::default() });
            }
        }
    }
    out
}
