use crate::bvh::Node;
use crate::tri::TriBvh;
use engine_core_mesh::v::*;
use wide::f32x8;

pub type Lanes = f32x8;
pub type Stack = Vec<(u32, Lanes)>;
pub type Ways = [Lanes; 3];

#[derive(Clone, Copy)]
pub struct Eight {
    o: V3,
    d: Ways,
    inv: Ways,
    low: V3,
    high: V3,
}

#[inline(always)]
fn inner(a: [Lanes; 3], b: [f32; 3]) -> Lanes {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Eight {
    #[inline]
    pub fn new(o: V3, d: Ways, reach: f32) -> Eight {
        let pad = 8.0 * f32::EPSILON * (o[0].abs().max(o[1].abs()).max(o[2].abs()) + reach);
        let inv = d.map(|x| x.abs().simd_gt(f32x8::splat(1e-20)).select(f32x8::ONE / x, f32x8::splat(1e20)));
        Eight { o, d, inv, low: o.map(|x| x + pad), high: o.map(|x| x - pad) }
    }

    #[inline]
    pub fn placed(&self, m: &[[f32; 4]; 3], reach: f32) -> Eight {
        Eight::new(crate::scene::xf_point(m, self.o), [0, 1, 2].map(|r| inner(self.d, [m[r][0], m[r][1], m[r][2]])), reach)
    }

    #[inline(always)]
    pub fn enters(&self, lo: V3, hi: V3, far: Lanes) -> Option<Lanes> {
        let (mut near, mut end) = (f32x8::ZERO, far);
        for k in 0..3 {
            let (a, b) = (self.inv[k] * (lo[k] - self.low[k]), self.inv[k] * (hi[k] - self.high[k]));
            near = near.fast_max(a.fast_min(b));
            end = end.fast_min(a.fast_max(b));
        }
        let open = near.simd_le(end);
        open.any().then(|| open.select(near, f32x8::splat(f32::INFINITY)))
    }

    #[inline(always)]
    fn meets(&self, tri: &[V3; 3], far: &mut Lanes) {
        let (e1, e2, s) = (sub(tri[1], tri[0]), sub(tri[2], tri[0]), sub(self.o, tri[0]));
        let (q, [x, y, z]) = (cross(s, e1), self.d);
        let p = [y * e2[2] - z * e2[1], z * e2[0] - x * e2[2], x * e2[1] - y * e2[0]];
        let det = inner(p, e1);
        let inv = f32x8::ONE / det;
        let (u, v, t) = (inner(p, s) * inv, inner(self.d, q) * inv, inv * dot(e2, q));
        let (none, one) = (f32x8::ZERO, f32x8::ONE);
        let inside = det.abs().simd_ge(f32x8::splat(1e-12)) & u.simd_ge(none) & u.simd_le(one) & v.simd_ge(none) & (u + v).simd_le(one) & t.simd_gt(none) & t.simd_lt(*far);
        *far = inside.select(t, *far);
    }

    #[inline(always)]
    pub fn walk(&self, nodes: &[Node], far: &mut Lanes, stack: &mut Stack, mut leaf: impl FnMut(u32, &mut Lanes, &mut Stack)) {
        let floor = stack.len();
        let Some(root) = nodes.first().filter(|n| self.enters(n.lo, n.hi, *far).is_some()) else { return };
        let mut n = root;
        loop {
            if n.n > 0 {
                (n.a..n.a + n.n).for_each(|k| leaf(k, far, stack));
            } else {
                let (l, r) = (&nodes[n.a as usize], &nodes[n.a as usize + 1]);
                match (self.enters(l.lo, l.hi, *far), self.enters(r.lo, r.hi, *far)) {
                    (Some(a), Some(b)) => {
                        let first = a.simd_le(b).to_bitmask().count_ones() >= 4;
                        stack.push(if first { (n.a + 1, b) } else { (n.a, a) });
                        n = if first { l } else { r };
                        continue;
                    }
                    (Some(_), None) => { n = l; continue; }
                    (None, Some(_)) => { n = r; continue; }
                    (None, None) => {}
                }
            }
            loop {
                if stack.len() == floor {
                    return;
                }
                let Some((at, near)) = stack.pop() else { return };
                if near.simd_le(*far).any() {
                    n = &nodes[at as usize];
                    break;
                }
            }
        }
    }
}

impl TriBvh {
    #[inline]
    pub fn eight(&self, rays: &Eight, far: &mut Lanes, stack: &mut Stack, skip: impl Fn(u32) -> bool) {
        if !self.is_empty() {
            rays.walk(&self.bvh.nodes, far, stack, |k, far, _| if !skip(self.bvh.items[k as usize]) { rays.meets(self.packed(k), far) });
        }
    }
}
