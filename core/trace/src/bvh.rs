use engine_core_mesh::v::*;

pub const LEAF: usize = 4;
const BINS: usize = 12;

#[derive(Clone, Copy)]
pub struct Node {
    pub lo: V3,
    pub hi: V3,
    pub a: u32,
    pub n: u32,
}

#[derive(Clone)]
pub struct Bvh {
    pub nodes: Vec<Node>,
    pub items: Vec<u32>,
}

fn area(lo: V3, hi: V3) -> f32 {
    let d = vmax(sub(hi, lo), [0.0; 3]);
    d[0] * d[1] + d[1] * d[2] + d[2] * d[0]
}

fn centre(b: &(V3, V3)) -> V3 {
    mul(add(b.0, b.1), 0.5)
}

const BIG: V3 = [f32::MAX; 3];
const SMALL: V3 = [f32::MIN; 3];

pub fn recip(d: V3) -> V3 {
    let r = |x: f32| if x.abs() > 1e-20 { 1.0 / x } else { 1e20f32.copysign(x) };
    [r(d[0]), r(d[1]), r(d[2])]
}

impl Bvh {
    pub fn build(boxes: &[(V3, V3)]) -> Bvh {
        let mut items: Vec<u32> = (0..boxes.len() as u32).collect();
        let cent: Vec<V3> = boxes.iter().map(centre).collect();
        let mut nodes = vec![Node { lo: [0.0; 3], hi: [0.0; 3], a: 0, n: 0 }];
        let mut todo = vec![(0usize, 0usize, items.len())];
        while let Some((ni, s, e)) = todo.pop() {
            let (mut lo, mut hi, mut clo, mut chi) = (BIG, SMALL, BIG, SMALL);
            for &i in &items[s..e] {
                (lo, hi) = (vmin(lo, boxes[i as usize].0), vmax(hi, boxes[i as usize].1));
                (clo, chi) = (vmin(clo, cent[i as usize]), vmax(chi, cent[i as usize]));
            }
            if e <= s {
                (lo, hi) = ([0.0; 3], [0.0; 3]);
            }
            nodes[ni] = Node { lo, hi, a: s as u32, n: (e - s) as u32 };
            if e - s <= LEAF {
                continue;
            }
            let ext = sub(chi, clo);
            let axis = if ext[0] >= ext[1] && ext[0] >= ext[2] { 0 } else if ext[1] >= ext[2] { 1 } else { 2 };
            if !(ext[axis] > 0.0) {
                let m = (s + e) / 2;
                Self::split(&mut nodes, &mut todo, ni, s, m, e);
                continue;
            }
            let k = BINS as f32 / ext[axis];
            let bin = |i: u32| (((cent[i as usize][axis] - clo[axis]) * k) as usize).min(BINS - 1);
            let mut bl = [(BIG, SMALL, 0usize); BINS];
            for &i in &items[s..e] {
                let b = &mut bl[bin(i)];
                (b.0, b.1, b.2) = (vmin(b.0, boxes[i as usize].0), vmax(b.1, boxes[i as usize].1), b.2 + 1);
            }
            let mut left = [(0f32, 0usize); BINS - 1];
            let (mut l0, mut l1, mut ln) = (BIG, SMALL, 0);
            for c in 0..BINS - 1 {
                (l0, l1, ln) = (vmin(l0, bl[c].0), vmax(l1, bl[c].1), ln + bl[c].2);
                left[c] = (if ln > 0 { area(l0, l1) * ln as f32 } else { 0.0 }, ln);
            }
            let (mut r0, mut r1, mut rn) = (BIG, SMALL, 0);
            let mut best = (f32::MAX, 0usize);
            for c in (0..BINS - 1).rev() {
                (r0, r1, rn) = (vmin(r0, bl[c + 1].0), vmax(r1, bl[c + 1].1), rn + bl[c + 1].2);
                let cost = left[c].0 + if rn > 0 { area(r0, r1) * rn as f32 } else { 0.0 };
                if left[c].1 > 0 && rn > 0 && cost < best.0 {
                    best = (cost, c);
                }
            }
            if best.0 == f32::MAX {
                let m = (s + e) / 2;
                Self::split(&mut nodes, &mut todo, ni, s, m, e);
                continue;
            }
            let (mut i, mut j) = (s, e);
            while i < j {
                if bin(items[i]) <= best.1 {
                    i += 1;
                } else {
                    j -= 1;
                    items.swap(i, j);
                }
            }
            Self::split(&mut nodes, &mut todo, ni, s, i, e);
        }
        Bvh { nodes, items }
    }

    fn split(nodes: &mut Vec<Node>, todo: &mut Vec<(usize, usize, usize)>, ni: usize, s: usize, m: usize, e: usize) {
        let c = nodes.len();
        nodes[ni].a = c as u32;
        nodes[ni].n = 0;
        nodes.push(nodes[ni]);
        nodes.push(nodes[ni]);
        todo.push((c, s, m));
        todo.push((c + 1, m, e));
    }

    pub fn bounds(&self) -> (V3, V3) {
        (self.nodes[0].lo, self.nodes[0].hi)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    #[inline]
    pub fn slab(n: &Node, o: V3, inv: V3, tmin: f32, tmax: f32) -> Option<f32> {
        use core::arch::wasm32::*;
        let (from, by) = (f32x4(o[0], o[1], o[2], 0.0), f32x4(inv[0], inv[1], inv[2], 1.0));
        let a = f32x4_mul(f32x4_sub(f32x4(n.lo[0], n.lo[1], n.lo[2], tmin), from), by);
        let b = f32x4_mul(f32x4_sub(f32x4(n.hi[0], n.hi[1], n.hi[2], tmax), from), by);
        let (near, far) = (f32x4_replace_lane::<3>(f32x4_pmin(a, b), tmin), f32x4_replace_lane::<3>(f32x4_pmax(a, b), tmax));
        let near = f32x4_pmax(near, i32x4_shuffle::<2, 3, 0, 1>(near, near));
        let far = f32x4_pmin(far, i32x4_shuffle::<2, 3, 0, 1>(far, far));
        let near = f32x4_extract_lane::<0>(f32x4_pmax(near, i32x4_shuffle::<1, 0, 3, 2>(near, near)));
        let far = f32x4_extract_lane::<0>(f32x4_pmin(far, i32x4_shuffle::<1, 0, 3, 2>(far, far)));
        (near <= far).then_some(near)
    }

    #[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
    #[inline]
    pub fn slab(n: &Node, o: V3, inv: V3, tmin: f32, tmax: f32) -> Option<f32> {
        let (mut t0, mut t1) = (tmin, tmax);
        for k in 0..3 {
            let (a, b) = ((n.lo[k] - o[k]) * inv[k], (n.hi[k] - o[k]) * inv[k]);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
        }
        (t0 <= t1).then_some(t0)
    }

    pub fn walk(&self, o: V3, inv: V3, tmax: f32, hit: impl FnMut(u32, f32) -> Option<f32>) -> f32 {
        self.walk_from(o, inv, 0.0, tmax, hit)
    }

    pub fn walk_from(&self, o: V3, inv: V3, tmin: f32, mut tmax: f32, mut hit: impl FnMut(u32, f32) -> Option<f32>) -> f32 {
        if self.items.is_empty() {
            return tmax;
        }
        let mut stack = [0u32; 64];
        let mut sp = 0usize;
        if Self::slab(&self.nodes[0], o, inv, tmin, tmax).is_none() {
            return tmax;
        }
        let mut cur = 0u32;
        loop {
            let n = self.nodes[cur as usize];
            if n.n > 0 {
                for k in n.a..n.a + n.n {
                    if let Some(t) = hit(self.items[k as usize], tmax) {
                        if t == f32::NEG_INFINITY {
                            return t;
                        }
                        tmax = t;
                    }
                }
            } else {
                let (l, r) = (n.a, n.a + 1);
                match (Self::slab(&self.nodes[l as usize], o, inv, tmin, tmax), Self::slab(&self.nodes[r as usize], o, inv, tmin, tmax)) {
                    (Some(tl), Some(tr)) => {
                        let (near, far) = if tl <= tr { (l, r) } else { (r, l) };
                        if sp < stack.len() {
                            stack[sp] = far;
                            sp += 1;
                        }
                        cur = near;
                        continue;
                    }
                    (Some(_), None) => {
                        cur = l;
                        continue;
                    }
                    (None, Some(_)) => {
                        cur = r;
                        continue;
                    }
                    (None, None) => {}
                }
            }
            loop {
                if sp == 0 {
                    return tmax;
                }
                sp -= 1;
                let c = stack[sp];
                if Self::slab(&self.nodes[c as usize], o, inv, tmin, tmax).is_some() {
                    cur = c;
                    break;
                }
            }
        }
    }
}
