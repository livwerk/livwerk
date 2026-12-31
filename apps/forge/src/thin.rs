use crate::simplify_uv::{Opts, simplify};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};

const SMALL: usize = 16;
const FEW: usize = 48;

fn draw(k: u32) -> f32 {
    engine_core_trace::scene::hash01(k.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995)
}

pub struct Parts {
    pub own: Vec<u32>,
    pub size: Vec<usize>,
    pub area: Vec<f32>,
    pub card: Vec<bool>,
}

pub fn parts(m: &Mesh) -> Parts {
    let w = topo::weld(&m.pos, 0.0);
    let (own, n) = topo::components(&m.idx, &w.class, w.n);
    let mut p = Parts { own, size: vec![0; n], area: vec![0.0; n], card: vec![false; n] };
    let mut edges: Vec<(u32, u32)> = m.idx.chunks_exact(3).flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).map(|(a, b)| { let (a, b) = (w.class[a as usize], w.class[b as usize]); (a.min(b), a.max(b)) }).collect();
    let mut open = vec![false; w.n];
    edges.sort_unstable();
    edges.chunk_by(|a, b| a == b).filter(|e| e.len() == 1).for_each(|e| (open[e[0].0 as usize], open[e[0].1 as usize]) = (true, true));
    for (t, k) in p.own.iter().enumerate() {
        let k = *k as usize;
        p.size[k] += 1;
        p.area[k] += len(m.face_normal(t)) * 0.5;
        p.card[k] |= m.tri(t).iter().any(|v| open[w.class[*v] as usize]);
    }
    p
}

pub fn cards(m: &Mesh, p: &Parts) -> Option<Vec<bool>> {
    let bits: Vec<bool> = p.size.iter().zip(&p.card).map(|(s, c)| *s <= SMALL && *c).collect();
    let loose: usize = p.size.iter().zip(&bits).filter(|x| *x.1).map(|x| x.0).sum();
    (bits.iter().filter(|b| **b).count() >= FEW && loose * 5 >= m.nt()).then_some(bits)
}

pub fn leafy(m: &Mesh) -> bool {
    cards(m, &parts(m)).is_some()
}

pub fn thin(m: &Mesh, to: usize) -> Mesh {
    let nt = m.nt();
    if to >= nt || nt < 24 {
        return m.clone();
    }
    let p = parts(m);
    if let Some(bits) = cards(m, &p) {
        return shed(m, to, &p, &bits);
    }
    let out = whole(m, to);
    if out.nt() * 10 <= to * 12 {
        return out;
    }
    let p = parts(&out);
    let all: f32 = p.area.iter().sum();
    let bits: Vec<bool> = p.area.iter().map(|a| a * 20.0 < all).collect();
    if bits.iter().filter(|b| **b).count() < 6 { out } else { shed(&out, to, &p, &bits) }
}

pub fn spans(m: &Mesh, p: &Parts) -> Vec<f32> {
    let mut box_of = vec![([f32::MAX; 3], [f32::MIN; 3]); p.size.len()];
    for (t, k) in p.own.iter().enumerate() {
        let b = &mut box_of[*k as usize];
        m.tri_pos(t).into_iter().for_each(|q| *b = (vmin(b.0, q), vmax(b.1, q)));
    }
    box_of.into_iter().map(|b| dist(b.0, b.1)).collect()
}

pub fn scatter(m: &Mesh, p: &Parts, to: usize) -> Mesh {
    let mut order: Vec<usize> = (0..p.size.len()).collect();
    order.sort_by_cached_key(|k| (-(p.area[*k].max(1e-12).log2() * 0.5).round() as i32, (draw(*k as u32) * 1e6) as u32));
    let (mut left, mut on) = (to, vec![false; p.size.len()]);
    let (mut had, mut kept) = (0f32, 0f32);
    for k in order {
        had += p.area[k];
        if p.size[k] <= left {
            left -= p.size[k];
            kept += p.area[k];
            on[k] = true;
        }
    }
    let grow = (had / kept.max(1e-9)).sqrt().clamp(1.0, 14.0);
    let mut mid = vec![([0f32; 3], 0f32); p.size.len()];
    for t in 0..m.nt() {
        let e = &mut mid[p.own[t] as usize];
        *e = (add(e.0, m.tri_pos(t).into_iter().fold([0.0; 3], add)), e.1 + 3.0);
    }
    let mut out = m.clone();
    let mut at = vec![u32::MAX; m.nv()];
    m.idx.chunks_exact(3).zip(&p.own).for_each(|(t, k)| t.iter().for_each(|v| at[*v as usize] = *k));
    for (q, k) in out.pos.iter_mut().zip(&at).filter(|x| *x.1 != u32::MAX && on[*x.1 as usize] && p.card[*x.1 as usize]) {
        let c = mul(mid[*k as usize].0, 1.0 / mid[*k as usize].1);
        *q = add(c, mul(sub(*q, c), grow));
    }
    out.keep_tris(&p.own.iter().map(|k| on[*k as usize]).collect::<Vec<_>>());
    out
}

pub fn flatten(m: &Mesh, to: usize, e: f32) -> Mesh {
    if m.nt() <= to {
        return m.clone();
    }
    let out = simplify(m, &Opts { target: to.max(4), max_error: e, uv_weight: 0.2, seam_weight: 1.0, only: None }, 180.0).0;
    if out.nt() < m.nt() { out } else { m.clone() }
}

fn shed(m: &Mesh, to: usize, p: &Parts, bits: &[bool]) -> Mesh {
    let small: Vec<bool> = p.own.iter().map(|k| bits[*k as usize]).collect();
    let (mut core, mut rest) = (m.clone(), m.clone());
    core.keep_tris(&small.iter().map(|x| !x).collect::<Vec<_>>());
    rest.keep_tris(&small);
    let count = parts(&rest).size.len();
    let trunk = ((core.nt() as f32 * (to as f32 / m.nt() as f32).sqrt()).max(12.0).min(to as f32 * 0.6) as usize).min(core.nt());
    let mut out = whole(&core, trunk);
    let left = to.saturating_sub(out.nt());
    let rest = flatten(&rest, left.max(count * 2), 0.0);
    out.append(&scatter(&rest, &parts(&rest), left), Xf::ID);
    out
}

fn whole(m: &Mesh, to: usize) -> Mesh {
    if to >= m.nt() {
        return m.clone();
    }
    let mut out = simplify(m, &Opts { target: to.max(4), max_error: 0.0, uv_weight: 0.3, seam_weight: 1.0, only: None }, 50.0).0;
    if out.nt() > to * 5 / 4 {
        out = simplify(&out, &Opts { target: to.max(4), max_error: 0.0, uv_weight: 0.05, seam_weight: 0.1, only: None }, 50.0).0;
    }
    if crate::carry::worth(m) {
        crate::carry::carry(m, &mut out, &crate::carry::What { uv2: false, ..Default::default() });
    }
    out
}
