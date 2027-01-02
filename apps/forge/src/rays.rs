use crate::ray::{Bvh, Hit};
use crate::scene::Soup;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use engine_core_trace::bvh::{Bvh as Tree, recip};
use engine_core_trace::scene::{inverse, xf_dir, xf_point};
use std::sync::{Arc, OnceLock};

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
    flat: OnceLock<Bvh>,
    tris: Vec<[V3; 3]>,
    top: Tree,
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
        let end = self.flat.len() as u32;
        let rays = Rays { tris: self.flat, flat: OnceLock::new(), ..Rays::new(Bvh::build(&[]), end, self.protos, self.list, true) };
        (end > 0 || !rays.list.is_empty()).then_some(Near { rays, own: self.own })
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
    pub fn who(&self, tri: u32) -> u32 {
        self.rays.find(tri).map_or_else(|| self.own[tri as usize], |(i, _)| self.rays.list[i].obj)
    }

    pub fn contact(&self, o: V3, d: V3, reach: f32, unit: u32) -> Option<Hit> {
        self.rays.beyond(o, d, 0.0, reach, unit, &mut |t, _, _, _| self.who(t) != unit)
    }

    pub fn parts(&self) -> (&[[V3; 3]], &[u32]) {
        (&self.rays.tris, &self.own)
    }

    pub fn some(&self, who: u32) -> bool {
        self.own.contains(&who) || self.rays.list.iter().any(|x| x.obj == who)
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
        Rays { flat: OnceLock::from(flat), tris: Vec::new(), top: Tree::build(&boxes), list, protos, end }
    }

    fn base(&self) -> &Bvh {
        self.flat.get_or_init(|| Bvh::build(&self.tris))
    }

    pub fn one(proto: u32, xf: Xf, obj: u32, nth: u32) -> One {
        One { proto, xf, inv: inverse(&rows(xf)), first: 0, obj, nth, mat: 0, plain: false }
    }

    pub fn find(&self, tri: u32) -> Option<(usize, u32)> {
        let i = self.list.partition_point(|x| x.first <= tri).checked_sub(1).filter(|_| tri >= self.end)?;
        Some((i, tri - self.list[i].first))
    }

    pub fn closest(&self, o: V3, d: V3, tmin: f32, tmax: f32, accept: Take) -> Option<Hit> {
        self.beyond(o, d, tmin, tmax, u32::MAX, accept)
    }

    pub fn beyond(&self, o: V3, d: V3, tmin: f32, tmax: f32, skip: u32, accept: Take) -> Option<Hit> {
        let mut best = self.base().closest(o, d, tmin, tmax, accept);
        if self.list.is_empty() {
            return best;
        }
        self.top.walk_from(o, recip(d), tmin, best.map_or(tmax, |h| h.t), |i, far| {
            let x = &self.list[i as usize];
            if x.obj == skip && skip != u32::MAX {
                return None;
            }
            let h = self.protos[x.proto as usize].bvh.closest(xf_point(&x.inv, o), xf_dir(&x.inv, d), tmin, far, &mut |k, u, v, t| accept(x.first + k, u, v, t))?;
            best = Some(Hit { tri: x.first + h.tri, ..h });
            Some(h.t)
        });
        best
    }

    pub fn first(&self, o: V3, d: V3, tmin: f32, tmax: f32, accept: Take) -> Option<Hit> {
        let mut best = self.base().closest(o, d, tmin, tmax, accept);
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
        if self.base().blocked(o, d, tmin, tmax, accept) {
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
        self.base().nearest(p, most)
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
        if self.base().blocked(o, d, tmin, tmax, accept) {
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
