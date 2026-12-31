use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub fn turned([a, b, c]: [V3; 3], n: V3) -> V3 {
    let k = if dot(cross(a, b), c) < 0.0 { -1.0 } else { 1.0 };
    norm_or(mul(add(add(mul(cross(b, c), n[0]), mul(cross(c, a), n[1])), mul(cross(a, b), n[2])), k), n)
}

pub enum Way {
    Bend(V3, f32),
    Twist(f32),
    Taper(Vec<f32>),
}

pub fn slice(m: &mut Mesh, c: V3, planes: &[(V3, Vec<f32>, f32)]) {
    let mut polys: Vec<(Vec<u32>, u16)> = std::mem::take(&mut m.idx).as_chunks::<3>().0.iter().map(|t| t.to_vec()).zip(std::mem::take(&mut m.tri_mat)).collect();
    for (axis, cuts, near) in planes {
        let far: Vec<f32> = m.pos.iter().map(|p| dot(sub(*p, c), *axis)).collect();
        let slot: Vec<(usize, usize)> = far.iter().map(|s| { let q = cuts.partition_point(|x| x <= s); if q > 0 && s - cuts[q - 1] < *near { (q - 1, q) } else if q < cuts.len() && cuts[q] - s < *near { (q, q + 1) } else { (q, q) } }).collect();
        let mut had: HashMap<(u32, u32, usize), u32> = HashMap::new();
        let mut out = Vec::with_capacity(polys.len());
        for (v, mat) in polys {
            let mut ring: Vec<(u32, usize, usize)> = Vec::new();
            for k in 0..v.len() {
                let (a, b) = (v[k], v[(k + 1) % v.len()]);
                let (i, j) = (slot[a as usize], slot[b as usize]);
                ring.push((a, i.0, i.1));
                let mut cross = |q: usize| {
                    let (x, y) = (a.min(b), a.max(b));
                    let id = *had.entry((x, y, q)).or_insert_with(|| {
                        let u = ((cuts[q] - far[x as usize]) / (far[y as usize] - far[x as usize])).clamp(0.0, 1.0);
                        m.push_mix(&[(x, 1.0 - u), (y, u)])
                    });
                    ring.push((id, q, q + 1));
                };
                if i.1 < j.0 { (i.1..j.0).for_each(&mut cross) } else { (j.1..i.0).rev().for_each(&mut cross) }
            }
            let (lo, hi) = ring.iter().fold((usize::MAX, 0), |(l, h), r| (l.min(r.2), h.max(r.1)));
            out.extend((lo..=hi.max(lo)).map(|s| (ring.iter().filter(|r| r.1 <= s && s <= r.2).map(|r| r.0).collect::<Vec<u32>>(), mat)).filter(|p| p.0.len() > 2));
        }
        polys = out;
    }
    for (l, mat) in polys {
        let n = l.len();
        let fan = |s: usize| (1..n - 1).map(move |k| [s, (s + k) % n, (s + k + 1) % n]);
        let area = |q: [usize; 3]| { let p = q.map(|i| m.pos[l[i] as usize]); len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) };
        let worst = |s: usize| fan(s).map(area).fold(f32::MAX, f32::min);
        let best = (1..n).fold((0, worst(0)), |b, s| { let w = worst(s); if w > b.1 * 1.01 { (s, w) } else { b } }).0;
        for q in fan(best) {
            let [a, b, c] = q.map(|i| l[i]);
            let p = [a, b, c].map(|i| m.pos[i as usize]);
            if p[0] != p[1] && p[1] != p[2] && p[0] != p[2] {
                m.push_tri(a, b, c, mat);
            }
        }
    }
}

pub fn warp(m: &mut Mesh, way: &Way, axis: V3, still: f32, slack: f32) {
    let (lo, hi) = m.bounds();
    let c = mul(add(lo, hi), 0.5);
    let (s0, s1) = m.pos.iter().fold((f32::MAX, f32::MIN), |(l, h), p| { let s = dot(sub(*p, c), axis); (l.min(s), h.max(s)) });
    let long = (s1 - s0).max(1e-9);
    let from = s0 + long * still;
    let f = |p: V3| -> V3 {
        let d = sub(p, c);
        let s = dot(d, axis) - from;
        let flat = madd(d, axis, -dot(d, axis));
        match way {
            Way::Bend(to, deg) => {
                let k = rad(*deg) / long;
                if fm::absf(k) < 1e-7 {
                    return p;
                }
                let (u, r, a) = (dot(flat, *to), 1.0 / k, k * s);
                let half = fm::sinf(a * 0.5);
                add(add(madd(c, axis, from + fm::sinf(a) * (r - u)), mul(*to, 2.0 * half * half * (r - u))), flat)
            }
            Way::Twist(deg) => {
                let a = rad(*deg) * s / long;
                add(add(madd(c, axis, from + s), mul(flat, fm::cosf(a))), mul(cross(axis, flat), fm::sinf(a)))
            }
            Way::Taper(l) => add(madd(c, axis, from + s), mul(flat, crate::cmd_curvy::along_list(l, (dot(d, axis) - s0) / long))),
        }
    };
    let wide = m.pos.iter().map(|p| { let d = sub(*p, c); len(madd(d, axis, -dot(d, axis))) }).fold(0.0, f32::max);
    let turns = |deg: f32, r: f32| { let step = 2.0 * fm::acosf((1.0 - slack / r.max(slack)).clamp(0.0, 1.0)); (rad(fm::absf(deg)) / step.clamp(0.02, 0.25)).ceil() as usize };
    let n = match way {
        Way::Bend(_, deg) => turns(*deg, long / rad(fm::absf(*deg)).max(1e-6) + wide),
        Way::Twist(deg) => turns(*deg, wide),
        Way::Taper(l) => if l.len() > 2 { (l.len() - 1) * 10 } else { 1 },
    }.min(4000);
    slice(m, c, &[(axis, (1..n).map(|i| s0 + long * i as f32 / n as f32).collect::<Vec<_>>(), long / n as f32 * 0.02)]);
    let h = dist(lo, hi) * 2e-3;
    let turn = |p: V3| [X, Y, Z].map(|e| mul(sub(f(madd(p, e, h)), f(madd(p, e, -h))), 0.5 / h));
    m.nrm = m.pos.iter().zip(&m.nrm).map(|(p, n)| turned(turn(*p), *n)).collect();
    m.pos = m.pos.iter().map(|p| f(*p)).collect();
}
