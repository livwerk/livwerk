use crate::bvh::{Bvh, Node, recip};
use engine_core_mesh::v::*;

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f32,
    pub tri: u32,
    pub u: f32,
    pub v: f32,
}

pub struct TriBvh {
    pub bvh: std::sync::Arc<Bvh>,
    tris: Vec<[V3; 3]>,
}

impl TriBvh {
    pub fn build(tris: &[[V3; 3]]) -> TriBvh {
        let boxes: Vec<(V3, V3)> = tris.iter().map(|t| (vmin(vmin(t[0], t[1]), t[2]), vmax(vmax(t[0], t[1]), t[2]))).collect();
        let bvh = Bvh::build(&boxes);
        let packed = bvh.items.iter().map(|i| tris[*i as usize]).collect();
        TriBvh { bvh: std::sync::Arc::new(bvh), tris: packed }
    }

    pub fn refit(&mut self, tris: &[[V3; 3]]) {
        let bvh = std::sync::Arc::make_mut(&mut self.bvh);
        for (t, i) in self.tris.iter_mut().zip(&bvh.items) {
            *t = tris[*i as usize];
        }
        for k in (0..bvh.nodes.len()).rev() {
            let n = bvh.nodes[k];
            let (lo, hi) = if n.n > 0 {
                self.tris[n.a as usize..(n.a + n.n) as usize].iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)))
            } else {
                let (a, b) = (bvh.nodes[n.a as usize], bvh.nodes[n.a as usize + 1]);
                (vmin(a.lo, b.lo), vmax(a.hi, b.hi))
            };
            (bvh.nodes[k].lo, bvh.nodes[k].hi) = (lo, hi);
        }
    }

    pub fn len(&self) -> usize {
        self.tris.len()
    }
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }
    pub fn bounds(&self) -> (V3, V3) {
        self.bvh.bounds()
    }

    pub(crate) fn packed(&self, k: u32) -> &[V3; 3] {
        &self.tris[k as usize]
    }

    fn node(&self, i: u32) -> &Node {
        &self.bvh.nodes[i as usize]
    }

    pub fn closest(&self, o: V3, d: V3, tmin: f32, tmax: f32, accept: &mut dyn FnMut(u32, f32, f32, f32) -> bool) -> Option<Hit> {
        self.closest_tol(o, d, tmin, tmax, 0.0, accept)
    }

    pub fn hit_tol(&self, o: V3, d: V3, tmin: f32, tmax: f32, eps: f32) -> Option<Hit> {
        self.closest_tol(o, d, tmin, tmax, eps, &mut |_, _, _, _| true)
    }

    fn closest_tol(&self, o: V3, d: V3, tmin: f32, tmax: f32, eps: f32, accept: &mut dyn FnMut(u32, f32, f32, f32) -> bool) -> Option<Hit> {
        if self.tris.is_empty() {
            return None;
        }
        let inv = recip(d);
        let (mut best, mut far) = (None, tmax);
        let mut stack = [(0u32, 0f32); 64];
        let mut sp = 0;
        if let Some(t) = Bvh::slab(self.node(0), o, inv, tmin, far) {
            (stack[0], sp) = ((0, t), 1);
        }
        while sp > 0 {
            sp -= 1;
            let (at, from) = stack[sp];
            if from > far {
                continue;
            }
            let node = self.node(at);
            if node.n > 0 {
                for k in node.a..node.a + node.n {
                    if let Some((t, u, v)) = tri_hit_tol(&self.tris[k as usize], o, d, eps) {
                        let id = self.bvh.items[k as usize];
                        if t > tmin && t < far && accept(id, u, v, t) {
                            far = t;
                            best = Some(Hit { t, tri: id, u, v });
                        }
                    }
                }
            } else if sp + 2 <= stack.len() {
                let (l, r) = (node.a, node.a + 1);
                match (Bvh::slab(self.node(l), o, inv, tmin, far), Bvh::slab(self.node(r), o, inv, tmin, far)) {
                    (Some(a), Some(b)) => {
                        let (near, other) = if a <= b { ((l, a), (r, b)) } else { ((r, b), (l, a)) };
                        stack[sp] = other;
                        stack[sp + 1] = near;
                        sp += 2;
                    }
                    (Some(a), None) => {
                        stack[sp] = (l, a);
                        sp += 1;
                    }
                    (None, Some(b)) => {
                        stack[sp] = (r, b);
                        sp += 1;
                    }
                    _ => {}
                }
            }
        }
        best
    }

    pub fn hit(&self, o: V3, d: V3, tmin: f32, tmax: f32) -> Option<Hit> {
        self.closest(o, d, tmin, tmax, &mut |_, _, _, _| true)
    }

    pub fn blocked(&self, o: V3, d: V3, tmin: f32, tmax: f32, accept: &mut dyn FnMut(u32, f32, f32, f32) -> bool) -> bool {
        if self.tris.is_empty() {
            return false;
        }
        let inv = recip(d);
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let node = self.node(stack[sp]);
            if Bvh::slab(node, o, inv, tmin, tmax).is_none() {
                continue;
            }
            if node.n > 0 {
                for k in node.a..node.a + node.n {
                    if let Some((t, u, v)) = tri_hit(&self.tris[k as usize], o, d) {
                        if t > tmin && t < tmax && accept(self.bvh.items[k as usize], u, v, t) {
                            return true;
                        }
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = node.a;
                stack[sp + 1] = node.a + 1;
                sp += 2;
            }
        }
        false
    }

    pub fn nearest(&self, p: V3, max_dist: f32) -> Option<(u32, V3, f32)> {
        if self.tris.is_empty() {
            return None;
        }
        let (mut best, mut far2) = (None, max_dist * max_dist);
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let node = self.node(stack[sp]);
            if box_dist2(node, p) > far2 {
                continue;
            }
            if node.n > 0 {
                for k in node.a..node.a + node.n {
                    let q = closest_on_tri(p, &self.tris[k as usize]);
                    let d = sub(p, q);
                    let d2 = dot(d, d);
                    if d2 < far2 {
                        far2 = d2;
                        best = Some((self.bvh.items[k as usize], q, d2));
                    }
                }
            } else if sp + 2 <= stack.len() {
                let (l, r) = (node.a, node.a + 1);
                let (dl, dr) = (box_dist2(self.node(l), p), box_dist2(self.node(r), p));
                let (near, other) = if dl <= dr { (l, r) } else { (r, l) };
                stack[sp] = other;
                stack[sp + 1] = near;
                sp += 2;
            }
        }
        best
    }
}

#[inline]
fn box_dist2(n: &Node, p: V3) -> f32 {
    let mut s = 0.0;
    for k in 0..3 {
        let d = (n.lo[k] - p[k]).max(p[k] - n.hi[k]).max(0.0);
        s += d * d;
    }
    s
}

#[inline]
pub fn tri_hit(tri: &[V3; 3], o: V3, d: V3) -> Option<(f32, f32, f32)> {
    tri_hit_tol(tri, o, d, 0.0)
}

#[inline]
pub fn tri_hit_tol(tri: &[V3; 3], o: V3, d: V3, eps: f32) -> Option<(f32, f32, f32)> {
    let (e1, e2) = (sub(tri[1], tri[0]), sub(tri[2], tri[0]));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det > -1e-12 && det < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, tri[0]);
    let u = dot(s, p) * inv;
    if !(-eps..=1.0 + eps).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < -eps || u + v > 1.0 + eps {
        return None;
    }
    Some((dot(e2, q) * inv, u, v))
}

pub fn closest_on_tri(p: V3, t: &[V3; 3]) -> V3 {
    let (a, b, c) = (t[0], t[1], t[2]);
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return madd(a, ab, d1 / (d1 - d3));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return madd(a, ac, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return madd(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let den = 1.0 / (va + vb + vc);
    add(a, add(mul(ab, vb * den), mul(ac, vc * den)))
}
