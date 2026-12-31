use crate::rt_graph::Level;
use engine_core_mesh::v::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Cons {
    pub kind: u8,
    pub dir: V3,
    pub at: V3,
    pub soft: V3,
    pub sw: f32,
    pub open: bool,
}

pub fn coarsen_cons(c: &Level, fine: &[Cons]) -> Vec<Cons> {
    c.kids
        .iter()
        .map(|k| {
            let a = fine[k[0] as usize];
            let Some(b) = (k[1] != u32::MAX).then(|| fine[k[1] as usize]) else { return a };
            let mut out = if b.kind > a.kind { b } else { a };
            out.open = a.open || b.open;
            let s = if dot(a.soft, b.soft) < 0.0 { -1.0 } else { 1.0 };
            let sum = add(mul(a.soft, a.sw), mul(b.soft, b.sw * s));
            out.sw = a.sw + b.sw;
            out.soft = norm_or(sum, a.soft);
            out
        })
        .collect()
}

#[inline]
fn tangent(v: V3, n: V3, fallback: V3) -> V3 {
    norm_or(sub(v, mul(n, dot(n, v))), fallback)
}

#[inline]
pub fn compat_o(q0: V3, n0: V3, q1: V3, n1: V3) -> (V3, V3) {
    let a = [q0, cross(n0, q0)];
    let b = [q1, cross(n1, q1)];
    let (mut best, mut bi, mut bj) = (-1.0f32, 0, 0);
    for i in 0..2 {
        for j in 0..2 {
            let s = dot(a[i], b[j]).abs();
            if s > best + 1e-6 {
                (best, bi, bj) = (s, i, j);
            }
        }
    }
    let d = dot(a[bi], b[bj]);
    (a[bi], if d < 0.0 { mul(b[bj], -1.0) } else { b[bj] })
}

#[inline]
pub fn middle(p0: V3, n0: V3, p1: V3, n1: V3) -> V3 {
    let (n0p0, n0p1, n1p0, n1p1, n0n1) = (dot(n0, p0), dot(n0, p1), dot(n1, p0), dot(n1, p1), dot(n0, n1));
    let denom = 1.0 / (1.0 - n0n1 * n0n1 + 1e-4);
    let l0 = 2.0 * (n0p1 - n0p0 - n0n1 * (n1p0 - n1p1)) * denom;
    let l1 = 2.0 * (n1p0 - n1p1 - n0n1 * (n0p1 - n0p0)) * denom;
    sub(mul(add(p0, p1), 0.5), mul(add(mul(n0, l0), mul(n1, l1)), 0.25))
}

#[inline]
fn floor_idx(q: V3, o: V3, n: V3, p: V3, inv: f32) -> [i32; 2] {
    let (t, d) = (cross(n, o), sub(p, q));
    [(dot(o, d) * inv).floor() as i32, (dot(t, d) * inv).floor() as i32]
}

#[inline]
fn lattice(q: V3, o: V3, n: V3, ij: [i32; 2], s: f32) -> V3 {
    add(q, add(mul(o, ij[0] as f32 * s), mul(cross(n, o), ij[1] as f32 * s)))
}

#[allow(clippy::too_many_arguments)]
#[inline]
pub fn compat_idx(p0: V3, n0: V3, q0: V3, o0: V3, p1: V3, n1: V3, q1: V3, o1: V3, s: f32) -> ([i32; 2], [i32; 2], f32) {
    let mid = middle(p0, n0, p1, n1);
    let inv = 1.0 / s;
    let (b0, b1) = (floor_idx(q0, o0, n0, mid, inv), floor_idx(q1, o1, n1, mid, inv));
    let (mut best, mut bi, mut bj) = (f32::INFINITY, [0; 2], [0; 2]);
    for i in 0..4 {
        let ii = [b0[0] + (i & 1), b0[1] + ((i & 2) >> 1)];
        let x0 = lattice(q0, o0, n0, ii, s);
        for j in 0..4 {
            let jj = [b1[0] + (j & 1), b1[1] + ((j & 2) >> 1)];
            let d = sub(x0, lattice(q1, o1, n1, jj, s));
            let c = dot(d, d);
            if c < best {
                (best, bi, bj) = (c, ii, jj);
            }
        }
    }
    (bi, bj, best)
}

#[inline]
pub fn round4(q: V3, o: V3, n: V3, p: V3, s: f32) -> V3 {
    let (t, d) = (cross(n, o), sub(p, q));
    add(q, add(mul(o, (dot(o, d) / s).round() * s), mul(t, (dot(t, d) / s).round() * s)))
}

fn sweep(l: &Level, x: &mut [V3], f: &(dyn Fn(&[V3], usize) -> V3 + Sync)) {
    for ph in &l.phases {
        let new: Vec<V3> = if ph.len() < 2048 {
            ph.iter().map(|i| f(x, *i as usize)).collect()
        } else {
            let xr: &[V3] = x;
            crate::par::rows(ph.len() as u32, &|k| f(xr, ph[k as usize] as usize))
        };
        for (i, v) in ph.iter().zip(new) {
            x[*i as usize] = v;
        }
    }
}

fn smooth_o(l: &Level, c: &[Cons], o: &[V3], i: usize) -> V3 {
    let n = l.n[i];
    if c[i].kind == 1 {
        return tangent(c[i].dir, n, o[i]);
    }
    let (mut sum, mut ws) = (o[i], 0f32);
    let mut eat = |v: V3, vn: V3, w: f32| {
        let (a, b) = compat_o(sum, n, v, vn);
        sum = tangent(add(mul(a, ws), mul(b, w)), n, sum);
        ws += w;
    };
    for &(j, w) in l.adj(i) {
        eat(o[j as usize], l.n[j as usize], w);
    }
    if c[i].sw > 0.0 {
        eat(tangent(c[i].soft, n, o[i]), n, c[i].sw);
    }
    sum
}

fn smooth_q(l: &Level, c: &[Cons], o: &[V3], q: &[V3], i: usize, s: f32) -> V3 {
    let (p, n) = (l.p[i], l.n[i]);
    if c[i].kind == 2 {
        return c[i].at;
    }
    let (mut sum, mut ws) = (q[i], 0f32);
    for &(j, w) in l.adj(i) {
        let j = j as usize;
        let (a, b, _) = compat_idx(p, n, sum, o[i], l.p[j], l.n[j], q[j], o[j], s);
        let (a, b) = (lattice(sum, o[i], n, a, s), lattice(q[j], o[j], l.n[j], b, s));
        sum = mul(add(mul(a, ws), mul(b, w)), 1.0 / (ws + w));
        ws += w;
        sum = sub(sum, mul(n, dot(n, sub(sum, p))));
    }
    if c[i].kind == 1 {
        let d = tangent(c[i].dir, n, o[i]);
        let base = c[i].at;
        sum = madd(base, d, dot(d, sub(sum, base)));
        return madd(sum, d, (dot(d, sub(p, sum)) / s).round() * s);
    }
    round4(sum, o[i], n, p, s)
}

pub fn solve(levels: &[Level], cons: &[Vec<Cons>], s: f32, iters: u32, seed: u64) -> (Vec<V3>, Vec<V3>) {
    let top = levels.len() - 1;
    let mut o: Vec<V3> = (0..levels[top].len())
        .map(|i| {
            let h = (seed ^ (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            rotate(perp(levels[top].n[i]), levels[top].n[i], (h >> 40) as f32 / (1u64 << 24) as f32 * 360.0)
        })
        .collect();
    for k in (0..=top).rev() {
        let l = &levels[k];
        for _ in 0..iters {
            sweep(l, &mut o, &|x, i| smooth_o(l, &cons[k], x, i));
        }
        if k > 0 {
            let f = &levels[k - 1];
            let mut fo = vec![[0f32; 3]; f.len()];
            for (pi, kid) in l.kids.iter().enumerate() {
                for &c in kid.iter().filter(|c| **c != u32::MAX) {
                    fo[c as usize] = tangent(o[pi], f.n[c as usize], perp(f.n[c as usize]));
                }
            }
            o = fo;
        }
    }
    let mut q: Vec<V3> = levels[top].p.clone();
    for k in (0..=top).rev() {
        let l = &levels[k];
        let ok = orient_at(levels, &o, k);
        for _ in 0..iters {
            sweep(l, &mut q, &|x, i| smooth_q(l, &cons[k], &ok, x, i, s));
        }
        if k > 0 {
            let f = &levels[k - 1];
            let fo = orient_at(levels, &o, k - 1);
            let mut fq = vec![[0f32; 3]; f.len()];
            for (pi, kid) in l.kids.iter().enumerate() {
                for &c in kid.iter().filter(|c| **c != u32::MAX) {
                    let (cp, cn) = (f.p[c as usize], f.n[c as usize]);
                    let x = sub(q[pi], mul(cn, dot(cn, sub(q[pi], cp))));
                    fq[c as usize] = round4(x, fo[c as usize], cn, cp, s);
                }
            }
            q = fq;
        }
    }
    (o, q)
}

fn orient_at(levels: &[Level], o0: &[V3], k: usize) -> Vec<V3> {
    let mut o = o0.to_vec();
    for l in levels.iter().take(k + 1).skip(1) {
        o = l.kids.iter().enumerate().map(|(i, kid)| tangent(o[kid[0] as usize], l.n[i], perp(l.n[i]))).collect();
    }
    o
}
