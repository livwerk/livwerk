use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::{BTreeMap, HashMap};

pub struct Want {
    pub to: V3,
    pub turn: f32,
    pub flip: bool,
    pub vee: bool,
    pub crease: f32,
}

pub struct Told {
    pub charts: usize,
    pub pull: f32,
    pub closed: usize,
}

struct Chart {
    tris: Vec<u32>,
    of: HashMap<u32, u32>,
    pos: Vec<V3>,
    idx: Vec<[u32; 3]>,
}

fn root(up: &mut [u32], mut t: u32) -> u32 {
    while up[t as usize] != t {
        up[t as usize] = up[up[t as usize] as usize];
        t = up[t as usize];
    }
    t
}

fn split(m: &Mesh, class: &[u32], crease: f32) -> Vec<Vec<u32>> {
    let least = fm::cosf(rad(crease));
    let face: Vec<V3> = (0..m.nt()).map(|t| norm_or(m.face_normal(t), Y)).collect();
    let mut up: Vec<u32> = (0..m.nt() as u32).collect();
    for g in topo::halves(&m.idx, class).chunk_by(|a, b| a.lo == b.lo && a.hi == b.hi).filter(|g| g.len() == 2) {
        if m.tri_mat[g[0].tri as usize] == m.tri_mat[g[1].tri as usize] && dot(face[g[0].tri as usize], face[g[1].tri as usize]) > least {
            let (a, b) = (root(&mut up, g[0].tri), root(&mut up, g[1].tri));
            up[a.max(b) as usize] = a.min(b);
        }
    }
    let mut by: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    (0..m.nt() as u32).for_each(|t| by.entry(root(&mut up, t)).or_default().push(t));
    by.into_values().collect()
}

fn chart(m: &Mesh, tris: Vec<u32>, class: &[u32]) -> Chart {
    let mut c = Chart { tris, of: HashMap::new(), pos: Vec::new(), idx: Vec::new() };
    for t in &c.tris {
        c.idx.push(m.tri(*t as usize).map(|v| {
            *c.of.entry(class[v]).or_insert_with(|| {
                c.pos.push(m.pos[v]);
                c.pos.len() as u32 - 1
            })
        }));
    }
    c
}

fn disc(c: &Chart) -> bool {
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for t in &c.idx {
        for k in 0..3 {
            *edges.entry((t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]))).or_default() += 1;
        }
    }
    edges.values().any(|n| *n == 1) && c.pos.len() as i64 - edges.len() as i64 + c.idx.len() as i64 == 1
}

fn heading(c: &Chart, uv: &[V2], to: V3) -> V2 {
    let mut sum = [0f32; 2];
    for t in &c.idx {
        let (p, q) = (t.map(|v| c.pos[v as usize]), t.map(|v| uv[v as usize]));
        let (e, f) = (sub(p[1], p[0]), sub(p[2], p[0]));
        let n = cross(e, f);
        let area = len(n);
        if area < 1e-14 {
            continue;
        }
        let n = mul(n, 1.0 / area);
        let d = madd(to, n, -dot(to, n));
        let (ee, ef, ff, de, df) = (dot(e, e), dot(e, f), dot(f, f), dot(d, e), dot(d, f));
        let det = ee * ff - ef * ef;
        if det < 1e-24 {
            continue;
        }
        let (a, b) = ((de * ff - df * ef) / det, (df * ee - de * ef) / det);
        (0..2).for_each(|k| sum[k] += area * (a * (q[1][k] - q[0][k]) + b * (q[2][k] - q[0][k])));
    }
    let l = fm::sqrtf(sum[0] * sum[0] + sum[1] * sum[1]);
    if l < 1e-12 { [0.0, 1.0] } else { [sum[0] / l, sum[1] / l] }
}

fn pull(c: &Chart, uv: &[V2]) -> Vec<(f32, f32)> {
    c.idx.iter().filter_map(|t| {
        let (p, q) = (t.map(|v| c.pos[v as usize]), t.map(|v| uv[v as usize]));
        let area = len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) * 0.5;
        (area > 1e-14).then(|| {
            let far = [0, 1, 2].map(|k| { let j = (k + 1) % 3; let d = [q[j][0] - q[k][0], q[j][1] - q[k][1]]; fm::sqrtf(d[0] * d[0] + d[1] * d[1]) / dist(p[j], p[k]).max(1e-9) });
            (far.iter().map(|x| (x - 1.0).abs()).fold(0.0, f32::max), area)
        })
    }).collect()
}

fn cut(m: &mut Mesh, uv: &mut Vec<[V2; 3]>) {
    let (idx, mats, old) = (std::mem::take(&mut m.idx), std::mem::take(&mut m.tri_mat), std::mem::take(uv));
    let mut mids: HashMap<(u32, u32), u32> = HashMap::new();
    for (t, q) in old.iter().enumerate() {
        let v = [idx[t * 3], idx[t * 3 + 1], idx[t * 3 + 2]];
        let side = q.map(|x| if x[0].abs() < 1e-7 { 0 } else if x[0] > 0.0 { 1 } else { -1 });
        let mut parts: [Vec<(u32, V2)>; 2] = Default::default();
        for k in 0..3 {
            let j = (k + 1) % 3;
            let at = (v[k], q[k]);
            (0..2).filter(|s| side[k] != [1, -1][*s]).for_each(|s| parts[s].push(at));
            if side[k] * side[j] < 0 {
                let f = q[k][0] / (q[k][0] - q[j][0]);
                let key = (v[k].min(v[j]), v[k].max(v[j]));
                let w = if key.0 == v[k] { f } else { 1.0 - f };
                let id = *mids.entry(key).or_insert_with(|| m.push_mix(&[(key.0, 1.0 - w), (key.1, w)]));
                parts.iter_mut().for_each(|p| p.push((id, [0.0, q[k][1] + (q[j][1] - q[k][1]) * f])));
            }
        }
        for p in parts.iter().filter(|p| p.iter().any(|x| x.1[0].abs() > 1e-7)) {
            for k in 1..p.len().saturating_sub(1) {
                m.push_tri(p[0].0, p[k].0, p[k + 1].0, mats[t]);
                uv.push([p[0].1, p[k].1, p[k + 1].1]);
            }
        }
    }
}

pub fn lay(m: &mut Mesh, w: &Want) -> (Vec<[V2; 3]>, Told) {
    let near = crate::solid::joined(&m.pos);
    let sewn = topo::weld(&m.pos.iter().zip(&m.uv).map(|(p, u)| [p[0] + u[0] * 1e3, p[1] + u[1] * 1e3, p[2]]).collect::<Vec<_>>(), 1e-6);
    let mut out = vec![[[0f32; 2]; 3]; m.nt()];
    let (mut told, mut pulls) = (Told { charts: 0, pull: 0.0, closed: 0 }, Vec::new());
    for tris in split(m, &near.class, w.crease) {
        let mut c = chart(m, tris, &near.class);
        if !disc(&c) {
            c = chart(m, std::mem::take(&mut c.tris), &sewn.class);
            told.closed += !disc(&c) as usize;
        }
        let mut uv = crate::lscm::flatten(&c.pos, &c.idx).uv;
        let turned = |t: &[u32; 3]| { let q = t.map(|v| uv[v as usize]); (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0]) };
        if c.idx.iter().map(turned).sum::<f32>() > 0.0 {
            uv.iter_mut().for_each(|p| p[0] = -p[0]);
        }
        let d = heading(&c, &uv, w.to);
        uv.iter_mut().for_each(|p| *p = [p[0] * d[1] - p[1] * d[0], p[0] * d[0] + p[1] * d[1]]);
        let (lo, hi) = uv.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
        let mid = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
        uv.iter_mut().for_each(|p| *p = [(p[0] - mid[0]) * if w.flip { -1.0 } else { 1.0 }, p[1] - mid[1]]);
        pulls.extend(pull(&c, &uv));
        told.charts += 1;
        for (t, i) in c.tris.iter().zip(&c.idx) {
            out[*t as usize] = i.map(|v| uv[v as usize]);
        }
    }
    if w.vee {
        cut(m, &mut out);
        out.iter_mut().filter(|q| q[0][0] + q[1][0] + q[2][0] < 0.0).for_each(|q| q.iter_mut().for_each(|p| p[0] = -p[0]));
    }
    let (s, k) = (fm::sinf(rad(w.turn)), fm::cosf(rad(w.turn)));
    out.iter_mut().flatten().for_each(|p| *p = [p[0] * k - p[1] * s, p[0] * s + p[1] * k]);
    pulls.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut left = pulls.iter().map(|x| x.1).sum::<f32>() * 0.02;
    told.pull = pulls.iter().find(|x| { left -= x.1; left <= 0.0 }).map_or(0.0, |x| x.0);
    (out, told)
}
