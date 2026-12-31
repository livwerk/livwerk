use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;
use std::collections::HashMap;

pub fn rnd(seed: u32, i: u32) -> f32 {
    (engine_core_mesh::noise::hash3(i as i32, (i >> 16) as i32, 7, seed) >> 8) as f32 / (1u32 << 24) as f32
}

pub struct Pt {
    pub p: V3,
    pub n: V3,
}

pub fn scatter(m: &Mesh, count: usize, min_dist: f32, seed: u32, keep: &dyn Fn(V3, V3) -> bool) -> Vec<Pt> {
    let mut cum = Vec::with_capacity(m.nt());
    let mut total = 0f64;
    for t in 0..m.nt() {
        total += len(m.face_normal(t)) as f64 * 0.5;
        cum.push(total);
    }
    let mut out: Vec<Pt> = Vec::new();
    if total <= 0.0 {
        return out;
    }
    let cell = min_dist.max(1e-4);
    let key = |p: V3| [0, 1, 2].map(|k| fm::floorf(p[k] / cell) as i64);
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    let tries = count.saturating_mul(30).max(64);
    for i in 0..tries as u32 {
        if out.len() >= count {
            break;
        }
        let r = rnd(seed, i * 3) as f64 * total;
        let t = cum.partition_point(|c| *c < r).min(m.nt() - 1);
        let (u, v) = (rnd(seed, i * 3 + 1), rnd(seed, i * 3 + 2));
        let su = fm::sqrtf(u);
        let w = [1.0 - su, su * (1.0 - v), su * v];
        let [a, b, c] = m.tri(t);
        let p = add(add(mul(m.pos[a], w[0]), mul(m.pos[b], w[1])), mul(m.pos[c], w[2]));
        let n = norm_or(m.face_normal(t), Y);
        if !keep(p, n) {
            continue;
        }
        let k = key(p);
        let near = (-1..=1).any(|dx| (-1..=1).any(|dy| (-1..=1).any(|dz| grid.get(&[k[0] + dx, k[1] + dy, k[2] + dz]).is_some_and(|l| l.iter().any(|j| dist(out[*j].p, p) < min_dist)))));
        if near && min_dist > 0.0 {
            continue;
        }
        grid.entry(k).or_default().push(out.len());
        out.push(Pt { p, n });
    }
    out
}

pub struct Hair {
    pub count: usize,
    pub length: f32,
    pub segs: u32,
    pub width: f32,
    pub curl: f32,
    pub gravity: f32,
    pub seed: u32,
    pub jitter: f32,
}

pub fn hair(scalp: &Mesh, o: &Hair, mat: &str) -> Mesh {
    let roots = scatter(scalp, o.count, 0.0, o.seed, &|_, _| true);
    let mut m = Mesh::new();
    let mi = m.mat(mat);
    let mut dirs: Vec<[f32; 4]> = Vec::new();
    for (k, r) in roots.iter().enumerate() {
        let rr = |i: u32| rnd(o.seed ^ 0x68e3_1da4, k as u32 * 8 + i);
        let len_k = o.length * (1.0 - o.jitter * rr(0));
        let step = len_k / o.segs.max(1) as f32;
        let side0 = norm(rotate(perp(r.n), r.n, 360.0 * rr(1)));
        let mut d = r.n;
        let mut p = r.p;
        let base = m.nv() as u32;
        for s in 0..=o.segs {
            let t = s as f32 / o.segs.max(1) as f32;
            let side = norm_or(sub(side0, mul(d, dot(side0, d))), perp(d));
            let half = 0.5 * o.width * (1.0 - 0.85 * t);
            let n = norm_or(cross(side, d), r.n);
            for (u, sg) in [(0.0, -1.0), (1.0, 1.0)] {
                m.push(madd(p, side, sg * half), n, [u, t], [255; 4]);
                dirs.push([d[0], d[1], d[2], 0.0]);
            }
            d = norm(add(rotate(d, r.n, o.curl), [0.0, -o.gravity * step * 4.0, 0.0]));
            p = madd(p, d, step);
        }
        for s in 0..o.segs {
            let (a, b, c, e) = (base + s * 2, base + s * 2 + 1, base + s * 2 + 3, base + s * 2 + 2);
            m.push_tri(a, b, c, mi);
            m.push_tri(a, c, e, mi);
        }
    }
    m.attrs.push(engine_core_mesh::Attr { name: "_DIR".into(), dim: 3, dir: true, vals: dirs });
    m
}
