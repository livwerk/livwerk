use crate::ray::Bvh;
use crate::sew::Opts;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

pub struct Sim<'a> {
    stretch: Vec<(u32, u32, f32)>,
    bend: Vec<(u32, u32, f32)>,
    body: &'a [[V3; 3]],
    bvh: Option<Bvh>,
}

const SEAM_SPEED: f32 = 1.0;

fn d2(a: V2, b: V2) -> f32 {
    fm::sqrtf((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]))
}

fn solve(x: &mut [V3], cons: &[(u32, u32, f32)], k: f32) {
    for &(a, b, rest) in cons {
        let (ia, ib) = (a as usize, b as usize);
        let d = sub(x[ib], x[ia]);
        let l = fm::sqrtf(dot(d, d));
        if l < 1e-12 {
            continue;
        }
        let c = (l - rest) / l * k * 0.5;
        x[ia] = madd(x[ia], d, c);
        x[ib] = madd(x[ib], d, -c);
    }
}

impl<'a> Sim<'a> {
    pub fn new(flat: &[V2], tris: &[[u32; 3]], body: &'a [[V3; 3]], _o: &Opts) -> Sim<'a> {
        let mut edges: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        for t in tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                edges.entry((a.min(b), a.max(b))).or_default().push(t[(k + 2) % 3]);
            }
        }
        let stretch = edges.keys().map(|(a, b)| (*a, *b, d2(flat[*a as usize], flat[*b as usize]))).collect();
        let bend = edges.values().filter(|o| o.len() == 2).map(|o| (o[0], o[1], d2(flat[o[0] as usize], flat[o[1] as usize]))).collect();
        Sim { stretch, bend, body, bvh: (!body.is_empty()).then(|| Bvh::build(body)) }
    }

    fn collide(&self, x: &mut V3, prev: V3, o: &Opts) {
        let Some(b) = &self.bvh else { return };
        let Some((t, q, _)) = b.nearest(*x, o.thickness * 4.0 + 0.05) else { return };
        let tri = self.body[t as usize];
        let n = norm_or(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])), Y);
        let s = dot(sub(*x, q), n);
        if s < o.thickness {
            let depth = o.thickness - s;
            *x = madd(*x, n, depth);
            let dx = sub(*x, prev);
            let tng = sub(dx, mul(n, dot(dx, n)));
            let l = len(tng);
            if l > 1e-12 {
                let k = if l <= o.friction * depth { 1.0 } else { (o.friction * depth / l).min(1.0) };
                *x = madd(*x, tng, -k);
            }
        }
    }

    pub fn sew(&self, mut x: Vec<V3>, pairs: &[(usize, usize)], o: &Opts) -> (Vec<V3>, f32) {
        let n = x.len();
        let mut v = vec![[0f32; 3]; n];
        let h = o.dt / o.iters.max(1) as f32;
        let total = o.sew_steps.max(1);
        for step in 0..total {
            let k = ((step + 1) as f32 / (total as f32 * 0.5)).min(1.0);
            for _ in 0..o.iters.max(1) {
                let prev = x.clone();
                for i in 0..n {
                    x[i] = madd(x[i], v[i], h);
                }
                for _ in 0..o.passes.max(1) {
                    solve(&mut x, &self.stretch, 1.0);
                    solve(&mut x, &self.bend, o.bend);
                }
                for &(a, b) in pairs {
                    let d = sub(x[b], x[a]);
                    let l = fm::sqrtf(dot(d, d));
                    if l < 1e-12 {
                        continue;
                    }
                    let step = (0.5 * k * l).min(SEAM_SPEED * h) / l;
                    x[a] = madd(x[a], d, step);
                    x[b] = madd(x[b], d, -step);
                }
                for i in 0..n {
                    self.collide(&mut x[i], prev[i], o);
                }
                let damp = o.damping.max(0.5);
                for i in 0..n {
                    v[i] = mul(sub(x[i], prev[i]), (1.0 - damp) / h);
                }
            }
        }
        let gap = pairs.iter().map(|&(a, b)| dist(x[a], x[b])).fold(0f32, f32::max);
        (x, gap)
    }

    pub fn drape(&self, x0: Vec<V3>, class: &[usize], o: &Opts) -> (Vec<V3>, (f32, f32, usize, f32, f32, f32)) {
        let n = x0.len();
        let (mut sum, mut cnt) = (vec![[0f32; 3]; n], vec![0u32; n]);
        for v in 0..n {
            sum[class[v]] = add(sum[class[v]], x0[v]);
            cnt[class[v]] += 1;
        }
        let mut x: Vec<V3> = (0..n).map(|v| if cnt[v] > 0 { mul(sum[v], 1.0 / cnt[v] as f32) } else { x0[v] }).collect();
        let remap = |c: &[(u32, u32, f32)]| -> Vec<(u32, u32, f32)> { c.iter().map(|&(a, b, r)| (class[a as usize] as u32, class[b as usize] as u32, r)).filter(|(a, b, _)| a != b).collect() };
        let (stretch, bend) = (remap(&self.stretch), remap(&self.bend));
        let live: Vec<usize> = (0..n).filter(|v| class[*v] == *v).collect();
        let mut v = vec![[0f32; 3]; n];
        let h = o.dt / o.iters.max(1) as f32;
        let mut speed = 0f32;
        for _ in 0..o.drape_steps * o.iters.max(1) {
            let prev = x.clone();
            for &i in &live {
                v[i][1] -= o.gravity * h;
                x[i] = madd(x[i], v[i], h);
            }
            for _ in 0..o.passes.max(1) {
                solve(&mut x, &stretch, 1.0);
                solve(&mut x, &bend, o.bend);
            }
            for &i in &live {
                self.collide(&mut x[i], prev[i], o);
            }
            speed = 0.0;
            for &i in &live {
                v[i] = mul(sub(x[i], prev[i]), (1.0 - o.damping) / h);
                speed = speed.max(len(v[i]));
            }
        }
        let (mut st, mut sq, mut at_y) = (0f32, 0f32, 0f32);
        let mut all: Vec<f32> = Vec::with_capacity(stretch.len());
        for &(a, b, r) in &stretch {
            if r > 1e-9 {
                let k = dist(x[a as usize], x[b as usize]) / r;
                if k - 1.0 > st {
                    (st, at_y) = (k - 1.0, (x[a as usize][1] + x[b as usize][1]) * 0.5);
                }
                sq = sq.max(1.0 - k);
                all.push(k - 1.0);
            }
        }
        all.sort_by(f32::total_cmp);
        let p99 = all.get(all.len() * 99 / 100).copied().unwrap_or(0.0);
        let inside = self.bvh.as_ref().map_or(0, |b| {
            live.iter().filter(|i| b.nearest(x[**i], 0.1).is_some_and(|(t, q, _)| { let tri = self.body[t as usize]; dot(sub(x[**i], q), cross(sub(tri[1], tri[0]), sub(tri[2], tri[0]))) < 0.0 })).count()
        });
        let out = (0..n).map(|v| x[class[v]]).collect();
        (out, (st, sq, inside, speed, p99, at_y))
    }
}
