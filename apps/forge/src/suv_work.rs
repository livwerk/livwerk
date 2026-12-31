use crate::suv::{self, Q10, WQ};
use engine_core_mesh::v::*;
use std::cmp::Ordering;

pub struct Cand {
    pub cost: f64,
    pub a: u32,
    pub b: u32,
    pub stamp: (u32, u32),
    pub to: V3,
}
impl PartialEq for Cand {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Cand {}
impl PartialOrd for Cand {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Cand {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost).then(o.a.cmp(&self.a)).then(o.b.cmp(&self.b))
    }
}

pub struct Plan {
    pub groups: Vec<(u32, u32, WQ)>,
    pub q: Q10,
}

pub struct Work {
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    pub twed: Vec<[u32; 3]>,
    pub alive: Vec<bool>,
    pub vtris: Vec<Vec<u32>>,
    pub locked: Vec<bool>,
    pub stamp: Vec<u32>,
    pub orig: Vec<V3>,
    pub uvsign: Vec<i8>,
    pub uv: Vec<[f64; 2]>,
    pub wq: Vec<WQ>,
    pub bq: Vec<Q10>,
    pub weight: Vec<f64>,
}

pub fn d3(p: V3) -> [f64; 3] {
    [p[0] as f64, p[1] as f64, p[2] as f64]
}

pub fn uv_area(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

impl Work {
    pub fn live(&self, v: u32) -> impl Iterator<Item = u32> + '_ {
        self.vtris[v as usize].iter().copied().filter(|t| self.alive[*t as usize])
    }

    pub fn neighbors(&self, v: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self.live(v).flat_map(|t| self.tris[t as usize]).filter(|x| *x != v).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn wedges(&self, v: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self.live(v).map(|t| {
            let k = self.tris[t as usize].iter().position(|x| *x == v).unwrap_or(0);
            self.twed[t as usize][k]
        }).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn plan(&self, a: u32, b: u32) -> Option<Plan> {
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        for t in self.live(a) {
            let tri = self.tris[t as usize];
            if let (Some(ka), Some(kb)) = (tri.iter().position(|x| *x == a), tri.iter().position(|x| *x == b)) {
                pairs.push((self.twed[t as usize][ka], self.twed[t as usize][kb]));
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        if pairs.len() == 2 && (pairs[0].0 == pairs[1].0 || pairs[0].1 == pairs[1].1) {
            return None;
        }
        let mut plan = Plan { groups: Vec::new(), q: suv::qadd(&self.bq[a as usize], &self.bq[b as usize]) };
        for w in self.wedges(a) {
            let partner = pairs.iter().find(|p| p.0 == w).map(|p| p.1);
            let x = partner.map_or(self.wq[w as usize], |p| suv::wadd(&self.wq[w as usize], &self.wq[p as usize]));
            plan.q = suv::qadd(&plan.q, &suv::reduced(&x));
            plan.groups.push((w, partner.unwrap_or(u32::MAX), x));
        }
        for w in self.wedges(b) {
            if !pairs.iter().any(|p| p.1 == w) {
                plan.q = suv::qadd(&plan.q, &suv::reduced(&self.wq[w as usize]));
                plan.groups.push((w, u32::MAX, self.wq[w as usize]));
            }
        }
        Some(plan)
    }

    pub fn candidate(&self, a: u32, b: u32) -> Option<Cand> {
        let (la, lb) = (self.locked[a as usize], self.locked[b as usize]);
        if la && lb {
            return None;
        }
        let q = self.plan(a, b)?.q;
        let (pa, pb) = (self.pos[a as usize], self.pos[b as usize]);
        let mut best: Option<(f64, V3)> = None;
        let mut consider = |p: V3| {
            let e = suv::qerr(&q, d3(p));
            if best.is_none_or(|b| e < b.0) {
                best = Some((e, p));
            }
        };
        if la {
            consider(pa);
        } else if lb {
            consider(pb);
        } else {
            consider(pa);
            consider(pb);
            let mid = mul(add(pa, pb), 0.5);
            consider(mid);
            if let Some(o) = suv::qmin(&q) {
                let o = [o[0] as f32, o[1] as f32, o[2] as f32];
                if dist(o, mid) <= 2.0 * dist(pa, pb) {
                    consider(o);
                }
            }
        }
        let (cost, to) = best?;
        Some(Cand { cost, a, b, stamp: (self.stamp[a as usize], self.stamp[b as usize]), to })
    }

    pub fn safe(&self, a: u32, b: u32, to: V3, plan: &Plan) -> bool {
        let shared = self.live(a).filter(|t| self.tris[*t as usize].contains(&b)).count();
        if shared == 0 || shared > 2 {
            return false;
        }
        let (na, nb) = (self.neighbors(a), self.neighbors(b));
        if na.iter().filter(|x| nb.binary_search(x).is_ok()).count() != shared {
            return false;
        }
        let opp = |v: u32, other: u32| -> Vec<(u32, u32)> {
            let mut e: Vec<(u32, u32)> = self.live(v).map(|t| self.tris[t as usize]).filter(|t| !t.contains(&other)).map(|t| {
                let r: Vec<u32> = t.iter().copied().filter(|x| *x != v).collect();
                (r[0].min(r[1]), r[0].max(r[1]))
            }).collect();
            e.sort_unstable();
            e
        };
        let eb = opp(b, a);
        if opp(a, b).iter().any(|e| eb.binary_search(e).is_ok()) {
            return false;
        }
        let p64 = d3(to);
        let new_uv: Vec<(u32, [f64; 2])> = plan.groups.iter().flat_map(|g| {
            let s = suv::best_uv(&g.2, p64).unwrap_or(self.uv[g.0 as usize]);
            [(g.0, s), (g.1, s)]
        }).collect();
        let uv_of = |w: u32| new_uv.iter().find(|x| x.0 == w).map_or(self.uv[w as usize], |x| x.1);
        for &v in &[a, b] {
            for t in self.live(v) {
                let tri = self.tris[t as usize];
                if tri.contains(&a) && tri.contains(&b) {
                    continue;
                }
                let p: [V3; 3] = tri.map(|x| self.pos[x as usize]);
                let q: [V3; 3] = tri.map(|x| if x == v { to } else { self.pos[x as usize] });
                let (n0, n1) = (cross(sub(p[1], p[0]), sub(p[2], p[0])), cross(sub(q[1], q[0]), sub(q[2], q[0])));
                let (l0, l1) = (len(n0), len(n1));
                if l1 < 1e-12 * (1.0 + l0) || dot(n0, n1) < 0.2 * l0 * l1 || dot(n1, self.orig[t as usize]) < 0.0 {
                    return false;
                }
                let sg = self.uvsign[t as usize];
                if sg != 0 {
                    let wd = self.twed[t as usize];
                    let s: [[f64; 2]; 3] = core::array::from_fn(|k| if tri[k] == v { uv_of(wd[k]) } else { self.uv[wd[k] as usize] });
                    if uv_area(s[0], s[1], s[2]) * sg as f64 <= 0.0 {
                        return false;
                    }
                }
            }
        }
        true
    }
}
