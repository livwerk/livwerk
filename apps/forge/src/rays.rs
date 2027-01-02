use crate::ray::{Bvh, Hit};
use crate::scene::Soup;
use engine_core_mesh::Mesh;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::bvh::{Bvh as Tree, recip};
use engine_core_trace::eight::{Eight, Lanes, Stack, Ways};
use engine_core_trace::scene::{inverse, xf_dir, xf_point};
use std::sync::Arc;

pub type Rows = [[f32; 4]; 3];

pub fn rows(x: Xf) -> Rows {
    core::array::from_fn(|r| [x.x[r], x.y[r], x.z[r], x.t[r]])
}

pub struct Proto {
    pub mesh: Mesh,
    pub mats: Vec<u32>,
    pub soup: Arc<Soup>,
    pub quad: Vec<u8>,
    pub bvh: Bvh,
}

pub struct One {
    pub proto: u32,
    pub xf: Xf,
    pub inv: Rows,
    pub first: u32,
    pub obj: u32,
    pub nth: u32,
    pub mat: u32,
    pub plain: bool,
}

pub struct Rays {
    flat: Bvh,
    top: Tree,
    boxes: Vec<(V3, V3)>,
    pub list: Vec<One>,
    pub protos: Vec<Arc<Proto>>,
    pub end: u32,
}

const LEVELS: [f32; 6] = [1.0, 0.35, 0.12, 0.04, 0.014, 0.005];

type Take<'a> = &'a mut dyn FnMut(u32, f32, f32, f32) -> bool;

#[derive(Default)]
pub struct Around {
    flat: Vec<[V3; 3]>,
    own: Vec<u32>,
    protos: Vec<Arc<Proto>>,
    list: Vec<One>,
}

static FORMS: crate::solid::Memo<Arc<Proto>> = crate::solid::Memo::new();
const BIG: usize = 1500;

pub fn trim() {
    FORMS.trim(3);
}

pub fn separate(o: &crate::stage::Obj) -> bool {
    o.mesh.nt() >= BIG || o.inst.len() > 1 && o.mesh.nt() * o.inst.len() > crate::scene::CROWD
}

fn alone(o: &crate::stage::Obj, form: u128) -> Option<Arc<Proto>> {
    let nt = o.mesh.nt();
    separate(o).then(|| FORMS.of(form, || {
        let pos: Vec<[V3; 3]> = (0..nt).map(|t| o.mesh.tri_pos(t)).collect();
        Arc::new(Proto { mesh: Mesh::new(), mats: Vec::new(), quad: Vec::new(), bvh: Bvh::build(&pos), soup: Arc::new(Soup { pos, ..Soup::empty() }) })
    }))
}

impl Around {
    pub fn of(l: &[(&crate::stage::Obj, u32, u128)]) -> Option<Near> {
        let mut out = Around::default();
        for ((o, who, _), one) in l.iter().zip(crate::par::rows(l.len() as u32, &|i| { let (o, _, form) = l[i as usize]; alone(o, form) })) {
            let places = o.places().into_iter();
            if let Some(p) = one {
                let k = out.protos.len() as u32;
                out.list.extend(places.enumerate().map(|(n, x)| Rays::one(k, x, *who, n as u32 + 1)));
                out.protos.push(p);
                continue;
            }
            places.for_each(|x| out.flat.extend((0..o.mesh.nt()).map(|t| o.mesh.tri_pos(t).map(|p| x.point(p)))));
            out.own.resize(out.flat.len(), *who);
        }
        out.seal()
    }

    pub fn bare(self) -> Near {
        Near { rays: Rays::new(Bvh::build(&[]), 0, Vec::new(), Vec::new(), true), own: Vec::new() }
    }

    fn seal(self) -> Option<Near> {
        let rays = Rays::new(Bvh::build(&self.flat), self.flat.len() as u32, self.protos, self.list, true);
        (!self.flat.is_empty() || !rays.list.is_empty()).then_some(Near { rays, own: self.own })
    }
}

pub fn placed_bounds(x: Xf, lo: V3, hi: V3) -> (V3, V3) {
    (0..8).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), k| { let p = x.point([0, 1, 2].map(|c| if k >> c & 1 == 0 { lo[c] } else { hi[c] })); (vmin(a, p), vmax(b, p)) })
}

pub fn span(l: &[&crate::stage::Obj]) -> (V3, V3) {
    let each = crate::par::rows(l.len() as u32, &|i| {
        let o = l[i as usize];
        if o.inst.len() > 1 && o.mesh.nt() * o.inst.len() > crate::scene::CROWD { o.bounds() } else { o.places().iter().flat_map(|x| o.mesh.pos.iter().map(|p| x.point(*p))).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (vmin(a, p), vmax(b, p))) }
    });
    each.into_iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), x| (vmin(a, x.0), vmax(b, x.1)))
}

pub struct Near {
    pub rays: Rays,
    own: Vec<u32>,
}

impl Near {
    pub fn open(&self, fan: &Fan, o: V3, n: V3, reach: f32, unit: u32) -> f32 {
        let (t, mut far, mut stack) = (perp(n), [reach; Fan::MOST], Stack::with_capacity(64));
        let b = cross(n, t);
        for (l, d) in &fan.groups {
            let d = [0, 1, 2].map(|k| d[0] * t[k] + d[1] * b[k] + d[2] * n[k]);
            let k = Lanes::ONE / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let mut lanes = Lanes::from(l.map(|s| if s < fan.many { reach } else { -1.0 }));
            self.eight(&Eight::new(o, d.map(|x| x * k), reach), &mut lanes, &mut stack, reach, unit);
            l.iter().zip(lanes.to_array()).filter(|x| *x.0 < fan.many).for_each(|(s, x)| far[*s] = x);
        }
        far[..fan.many].iter().map(|x| if *x < reach { x / reach * 0.8 } else { 1.0 }).sum::<f32>() / fan.many as f32
    }

    fn eight(&self, e: &Eight, far: &mut Lanes, stack: &mut Stack, reach: f32, unit: u32) {
        let r = &self.rays;
        r.flat.eight(e, far, stack, |t| self.own[t as usize] == unit);
        e.walk(&r.top.nodes, far, stack, |k, far, stack| {
            let i = r.top.items[k as usize] as usize;
            let (x, (lo, hi)) = (&r.list[i], r.boxes[i]);
            if x.obj != unit && e.enters(lo, hi, *far).is_some() {
                r.protos[x.proto as usize].bvh.eight(&e.placed(&x.inv, reach), far, stack, |_| false);
            }
        });
    }
}

pub struct Fan {
    many: usize,
    groups: Vec<([usize; 8], Ways)>,
}

impl Fan {
    pub const MOST: usize = 128;

    pub fn new(many: usize, turn: f32) -> Fan {
        let around = |s: usize| 2.399_963 * s as f32;
        let way = |s: usize| {
            let (u, a) = ((s.min(many - 1) as f32 + 0.5) / many as f32, around(s.min(many - 1)) + turn);
            let r = fm::sqrtf(u);
            [r * fm::cosf(a), r * fm::sinf(a), fm::sqrtf(1.0 - u)]
        };
        let mut order: Vec<usize> = (0..many).collect();
        order[8.min(many)..].sort_by(|a, b| around(*a).rem_euclid(core::f32::consts::TAU).total_cmp(&around(*b).rem_euclid(core::f32::consts::TAU)));
        Fan { many, groups: order.chunks(8).map(|l| {
            let l: [usize; 8] = core::array::from_fn(|k| l.get(k).copied().unwrap_or(usize::MAX));
            let all = l.map(way);
            (l, [0, 1, 2].map(|k| Lanes::from(all.map(|d| d[k]))))
        }).collect() }
    }
}

impl Rays {
    pub fn new(flat: Bvh, end: u32, protos: Vec<Arc<Proto>>, mut list: Vec<One>, tree: bool) -> Rays {
        let mut at = end;
        for x in &mut list {
            x.first = at;
            at += protos[x.proto as usize].soup.pos.len() as u32;
        }
        let boxes: Vec<(V3, V3)> = list.iter().filter(|_| tree).map(|x| {
            let (lo, hi) = protos[x.proto as usize].bvh.bounds();
            placed_bounds(x.xf, lo, hi)
        }).collect();
        Rays { flat, top: Tree::build(&boxes), boxes, list, protos, end }
    }

    pub fn one(proto: u32, xf: Xf, obj: u32, nth: u32) -> One {
        One { proto, xf, inv: inverse(&rows(xf)), first: 0, obj, nth, mat: 0, plain: false }
    }

    pub fn find(&self, tri: u32) -> Option<(usize, u32)> {
        let i = self.list.partition_point(|x| x.first <= tri).checked_sub(1).filter(|_| tri >= self.end)?;
        Some((i, tri - self.list[i].first))
    }

    pub fn closest(&self, o: V3, d: V3, tmin: f32, tmax: f32, accept: Take) -> Option<Hit> {
        let mut best = self.flat.closest(o, d, tmin, tmax, accept);
        if self.list.is_empty() {
            return best;
        }
        self.top.walk_from(o, recip(d), tmin, best.map_or(tmax, |h| h.t), |i, far| {
            let x = &self.list[i as usize];
            let h = self.protos[x.proto as usize].bvh.closest(xf_point(&x.inv, o), xf_dir(&x.inv, d), tmin, far, &mut |k, u, v, t| accept(x.first + k, u, v, t))?;
            best = Some(Hit { tri: x.first + h.tri, ..h });
            Some(h.t)
        });
        best
    }

    pub fn first(&self, o: V3, d: V3, tmin: f32, tmax: f32, accept: Take) -> Option<Hit> {
        let mut best = self.flat.closest(o, d, tmin, tmax, accept);
        self.top.walk_from(o, recip(d), tmin, best.map_or(tmax, |h| h.t), |i, far| {
            let x = &self.list[i as usize];
            let (b, p, q) = (&self.protos[x.proto as usize].bvh, xf_point(&x.inv, o), xf_dir(&x.inv, d));
            let h = if x.plain { b.hit(p, q, tmin, far)? } else { b.closest(p, q, tmin, far, &mut |k, u, v, t| accept(x.first + k, u, v, t))? };
            best = Some(Hit { tri: x.first + h.tri, ..h });
            Some(h.t)
        });
        best
    }

    pub fn dark(&self, o: V3, d: V3, tmin: f32, tmax: f32, accept: Take) -> bool {
        if self.flat.blocked(o, d, tmin, tmax, accept) {
            return true;
        }
        let mut shut = false;
        self.top.walk_from(o, recip(d), tmin, tmax, |i, far| {
            let x = &self.list[i as usize];
            let (b, p, q) = (&self.protos[x.proto as usize].bvh, xf_point(&x.inv, o), xf_dir(&x.inv, d));
            shut = b.blocked(p, q, tmin, far, &mut |k, u, v, t| x.plain || accept(x.first + k, u, v, t));
            shut.then_some(f32::NEG_INFINITY)
        });
        shut
    }

    pub fn hit(&self, o: V3, d: V3, tmin: f32, tmax: f32) -> Option<Hit> {
        self.closest(o, d, tmin, tmax, &mut |_, _, _, _| true)
    }

    pub fn nearest(&self, p: V3, most: f32) -> Option<(u32, V3, f32)> {
        self.flat.nearest(p, most)
    }

    pub fn flat(&self, base: &Soup, eye: V3, room: usize) -> Soup {
        let size: Vec<(V3, f32, usize)> = self.protos.iter().map(|p| { let (l, h) = p.mesh.bounds(); (mul(add(l, h), 0.5), dist(l, h) * 0.5, p.mesh.nt()) }).collect();
        let near: Vec<f32> = self.list.iter().map(|x| {
            let (c, r, _) = size[x.proto as usize];
            let r = r * len(x.xf.x);
            (r / (dist(x.xf.point(c), eye) - r).max(r * 0.2)).powi(2)
        }).collect();
        let level = |i: usize, k: f32| {
            let want = (near[i] * k).min(1.0);
            LEVELS.iter().rposition(|l| *l >= want).unwrap_or(0)
        };
        let total = |k: f32| self.list.iter().enumerate().map(|(i, x)| (size[x.proto as usize].2 as f32 * LEVELS[level(i, k)]) as f64).sum::<f64>();
        let left = room.saturating_sub(base.pos.len()).max(room / 4) as f64;
        let (mut lo, mut hi) = (1e-6f32, 1e6f32);
        if total(hi) > left {
            for _ in 0..40 {
                let k = (lo * hi).sqrt();
                if total(k) > left { hi = k } else { lo = k }
            }
        } else {
            lo = hi;
        }
        let pick: Vec<usize> = (0..self.list.len()).map(|i| level(i, lo)).collect();
        let used: std::collections::BTreeSet<(usize, usize)> = self.list.iter().zip(&pick).map(|(x, l)| (x.proto as usize, *l)).collect();
        let used: Vec<(usize, usize)> = used.into_iter().collect();
        let made = crate::par::rows(used.len() as u32, &|i| {
            let (p, l) = used[i as usize];
            crate::thin::thin(&self.protos[p].mesh, (size[p].2 as f32 * LEVELS[l]) as usize)
        });
        let kinds: std::collections::BTreeMap<(usize, usize), Mesh> = used.into_iter().zip(made).collect();
        let (mut out, mut quad) = (base.clone(), Vec::new());
        for (x, l) in self.list.iter().zip(&pick) {
            let m = &kinds[&(x.proto as usize, *l)];
            let pos: Vec<V3> = m.pos.iter().map(|p| x.xf.point(*p)).collect();
            let nrm: Vec<V3> = m.nrm.iter().map(|n| x.xf.normal(*n)).collect();
            out.take(&mut quad, m, (&pos, &nrm), false, &self.protos[x.proto as usize].mats, x.obj);
        }
        out
    }

    pub fn blocked(&self, o: V3, d: V3, tmin: f32, tmax: f32, accept: Take) -> bool {
        if self.flat.blocked(o, d, tmin, tmax, accept) {
            return true;
        }
        let mut shut = false;
        if !self.list.is_empty() {
            self.top.walk_from(o, recip(d), tmin, tmax, |i, far| {
                let x = &self.list[i as usize];
                shut = self.protos[x.proto as usize].bvh.blocked(xf_point(&x.inv, o), xf_dir(&x.inv, d), tmin, far, &mut |k, u, v, t| accept(x.first + k, u, v, t));
                shut.then_some(f32::NEG_INFINITY)
            });
        }
        shut
    }
}
