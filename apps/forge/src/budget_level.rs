use crate::budget_join::Group;
use crate::simplify_uv::{Opts, simplify};
use crate::stage::Stage;
use crate::thin::{self, Parts};
use crate::turned::{self, Turned};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const STEPS: usize = 36;
const RISE: f32 = 1.5;
const CAP: f32 = 0.045;
const THICK: f32 = 0.3;
const BROAD: f32 = 0.04;
const SPARSE: f32 = 0.3;
pub const BOARDS: usize = 8;

#[derive(Clone)]
struct Lump {
    mesh: Arc<Mesh>,
    span: f32,
    cap: f32,
    done: f32,
}

#[derive(Clone)]
pub struct Rung {
    lumps: Vec<Lump>,
    round: Arc<Mesh>,
    flat: Option<Arc<Mesh>>,
    leaves: Option<Arc<Mesh>>,
    pub boards: bool,
    off: f32,
}

impl Rung {
    pub fn nt(&self) -> usize {
        if self.boards { BOARDS } else { self.lumps.iter().map(|l| l.mesh.nt()).sum::<usize>() + self.round.nt() + self.leaves.as_ref().map_or(0, |l| l.nt()) }
    }

    pub fn whole(&self) -> Mesh {
        let mut m = Mesh::new();
        self.lumps.iter().map(|l| &l.mesh).chain([&self.round]).chain(&self.leaves).for_each(|x| m.append(x, Xf::ID));
        m
    }
}

pub struct Item {
    pub id: String,
    pub copies: usize,
    pub was: usize,
    pub bakes: bool,
    whole: Option<Mesh>,
    scale: f32,
    care: f32,
    leaves: Option<(usize, f32)>,
    turned: Vec<(Turned, f32)>,
    span: f32,
    least: usize,
    uv: f32,
    fades: bool,
    many: bool,
    cut: bool,
    first: Rung,
    before: Option<Rung>,
    now: Rung,
    still: bool,
}

pub struct Ladder {
    pub items: Vec<Item>,
    base: f32,
    step: usize,
}

fn error(l: &Ladder, step: usize) -> f32 {
    if step == 0 { 0.0 } else { l.base * RISE.powi(step as i32 - 1) }
}

fn picked(m: &Mesh, p: &Parts, on: &dyn Fn(usize) -> bool) -> Mesh {
    let mut out = m.clone();
    out.keep_tris(&p.own.iter().map(|k| on(*k as usize)).collect::<Vec<_>>());
    out
}

fn lumps(m: &Mesh, p: &Parts, on: &dyn Fn(usize) -> bool, rigged: bool) -> Vec<Lump> {
    let wide = thin::spans(m, p);
    let mut bulk = vec![0f64; p.size.len()];
    for (t, k) in p.own.iter().enumerate() {
        let q = m.tri_pos(t);
        bulk[*k as usize] += dot(q[0], cross(q[1], q[2])) as f64 / 6.0;
    }
    let cap = |k: usize| if p.card[k] { wide[k] * CAP } else { (wide[k] * CAP).min((2.0 * bulk[k].abs() / p.area[k].max(1e-20) as f64) as f32 * THICK) };
    if rigged {
        return vec![Lump { mesh: Arc::new(m.clone()), span: dist(m.bounds().0, m.bounds().1), cap: dist(m.bounds().0, m.bounds().1) * 0.01, done: 0.0 }];
    }
    let class = |k: usize| ((cap(k).max(1e-9).log2() * 2.0).floor() as i32, (wide[k].max(1e-9).log2() * 2.0).floor() as i32);
    let mut by: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    (0..p.size.len()).filter(|k| on(*k)).for_each(|k| by.entry(class(k)).or_default().push(k));
    by.into_values().map(|l| {
        let set: BTreeSet<usize> = l.iter().copied().collect();
        Lump { mesh: Arc::new(picked(m, p, &|k| set.contains(&k))), span: l.iter().map(|k| wide[*k]).fold(0.0, f32::max), cap: l.iter().map(|k| cap(*k)).fold(f32::MAX, f32::min), done: 0.0 }
    }).collect()
}

fn faceted(m: &Mesh) -> bool {
    if !(13..=400).contains(&m.nt()) || m.nrm.len() != m.nv() {
        return false;
    }
    let mut planes = BTreeSet::new();
    (0..m.nt()).all(|t| {
        let n = norm_or(m.face_normal(t), Z);
        planes.insert(n.map(|x| (x * 50.0).round() as i32));
        m.tri(t).iter().all(|i| dot(m.nrm[*i], n) > 0.999)
    }) && planes.len() >= 20 && planes.len() * 4 > m.nt()
}

impl Item {
    fn new(st: &Stage, id: &str, bakes: bool, tiled: bool, fades: bool) -> Item {
        let o = &st.objs[id];
        let m = &o.mesh;
        let rigged = m.skinned() || !m.morphs.is_empty() || o.rig.is_some();
        let scale = o.places().iter().map(|x| len(x.x).max(len(x.y)).max(len(x.z))).fold(1e-9, f32::max);
        let (lo, hi) = m.bounds();
        let p = thin::parts(m);
        let bits = if rigged { None } else { thin::cards(m, &p) }.unwrap_or_else(|| vec![false; p.size.len()]);
        let leaves = bits.contains(&true).then(|| picked(m, &p, &|k| bits[k]));
        let bare: Vec<bool> = m.mats.iter().map(|n| { let t = st.mat(n); bakes || t.base_tex.as_deref().is_none_or(|t| t.starts_with("colors")) && t.normal_tex.is_none() && t.emit_tex.is_none() && t.ao_tex.is_none() }).collect();
        let mut own: Vec<Vec<usize>> = vec![Vec::new(); p.size.len()];
        p.own.iter().enumerate().for_each(|(t, k)| own[*k as usize].push(t));
        let wide = thin::spans(m, &p);
        let turned: Vec<Option<(Turned, f32)>> = own.iter().enumerate().map(|(k, l)| if rigged || bits[k] || !bare[m.tri_mat[l[0]] as usize] { None } else { turned::find(m, l).map(|t| (t, wide[k])) }).collect();
        let round = picked(m, &p, &|k| turned[k].is_some());
        let flat = leaves.map(Arc::new);
        let size = flat.as_ref().map(|l| { let q = thin::parts(l); (q.area.len(), (q.area.iter().sum::<f32>() / q.area.len().max(1) as f32).sqrt()) });
        let now = Rung { lumps: lumps(m, &p, &|k| !bits[k] && turned[k].is_none(), rigged), round: Arc::new(round), leaves: flat.clone(), flat, boards: false, off: 0.0 };
        Item { id: id.into(), copies: o.copies(), was: m.nt(), bakes, whole: Some(m.clone()), scale, care: 1.0, leaves: size, turned: turned.into_iter().flatten().collect(), span: dist(lo, hi), least: if rigged { m.nt() / 4 } else { 12 }, uv: if tiled { 0.3 } else if bakes { 0.0 } else { 0.1 }, fades, many: p.size.len() > 5, cut: !rigged && faceted(m), first: now.clone(), before: None, now, still: !rigged && faceted(m) }
    }

    fn climb(&self, from: &Rung, e: f32) -> Option<Rung> {
        let e = e / self.scale * self.care;
        if self.fades && self.span < e * 0.6 || from.boards {
            return (!from.boards && from.nt() > 0).then(|| Rung { lumps: Vec::new(), round: Arc::new(Mesh::new()), flat: None, leaves: None, boards: false, off: from.off });
        }
        let mut to = from.clone();
        let near = |w: f32| !self.many || w >= e || w >= self.span * 0.5;
        to.lumps.retain(|l| near(l.span));
        for l in to.lumps.iter_mut().filter(|l| l.mesh.nt() > 12) {
            let tight = e.min(l.cap);
            if tight <= l.done {
                continue;
            }
            let s = Opts { target: self.least.max(4), max_error: tight, uv_weight: self.uv, seam_weight: self.uv.max(0.1), only: None };
            let k = simplify(&l.mesh, &s, 50.0).0;
            l.done = tight;
            to.off = to.off.max(tight * self.scale);
            if k.nt() < l.mesh.nt() {
                l.mesh = Arc::new(k);
            }
        }
        if !self.turned.is_empty() {
            let mut m = Mesh::new();
            m.mats = from.round.mats.clone();
            self.turned.iter().filter(|t| near(t.1)).for_each(|t| t.0.build(&mut m, e));
            if m.nt() < to.round.nt() {
                to.round = Arc::new(m);
                to.off = to.off.max(self.turned.iter().map(|t| t.0.off(e)).fold(0.0, f32::max) * self.scale);
            }
        }
        if let (Some((n, size)), Some(m)) = (self.leaves, &from.flat) {
            let flat = thin::flatten(m, n * 2, e.min(size * 0.12));
            let f = (size / (size + e).max(size)).powi(2);
            if f < SPARSE && !self.fades {
                return Some(Rung { lumps: Vec::new(), round: Arc::new(Mesh::new()), flat: None, leaves: None, boards: true, off: to.off });
            }
            let few = thin::scatter(&flat, &thin::parts(&flat), (flat.nt() as f32 * f) as usize);
            to.flat = Some(Arc::new(flat));
            if to.leaves.as_ref().is_some_and(|l| few.nt() < l.nt()) {
                to.leaves = Some(Arc::new(few));
            }
        }
        (to.nt() < from.nt()).then_some(to)
    }

    fn worth(&self) -> f32 {
        self.span * self.scale
    }

    pub fn shaped(&self) -> Mesh {
        if self.now.nt() == self.was && let Some(m) = &self.whole { m.clone() } else { self.now.whole() }
    }

    pub fn boards(&self) -> bool {
        self.now.boards
    }
}

impl Ladder {
    pub fn new(st: &Stage, ids: &[String], solid_ones: &BTreeSet<String>, groups: &[Group]) -> Ladder {
        let into: BTreeMap<&String, bool> = groups.iter().flat_map(|g| g.set.iter().map(|i| (i, solid_ones.contains(&g.name)))).collect();
        let (lo, hi) = ids.iter().map(|i| st.objs[i].bounds()).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), (l, h)| (vmin(a, l), vmax(b, h)));
        let diag = dist(lo, hi).max(1e-6);
        let mut items: Vec<Item> = crate::par::rows(ids.len() as u32, &|i| {
            let id = &ids[i as usize];
            let (bakes, tiled) = crate::budget_tris::manner(st, id);
            let sheet = solid_ones.contains(id) || into.get(id) == Some(&true);
            Item::new(st, id, (bakes || sheet) && !into.contains_key(id), tiled && !sheet, into.contains_key(id))
        });
        items.iter_mut().for_each(|i| i.care = (diag * BROAD / i.worth().max(1e-9)).min(1.0) * (i.copies as f32).powf(0.15));
        Ladder { items, base: diag * 1e-5, step: 0 }
    }

    fn sum(&self) -> f64 {
        self.items.iter().map(|i| i.now.nt() as f64 * i.copies as f64).sum()
    }

    pub fn error(&self) -> f32 {
        self.items.iter().map(|i| i.now.off).fold(0.0, f32::max)
    }

    pub fn down(&mut self, aim: f64) {
        self.slide(aim);
        if self.sum() < aim * 0.8 && self.items.iter().any(|i| i.now.boards && !i.still) {
            for i in &mut self.items {
                i.still = i.now.boards || i.cut;
                if !i.still {
                    i.now = i.first.clone();
                }
            }
            self.step = 0;
            self.slide(aim);
        }
    }

    fn slide(&mut self, aim: f64) {
        let mut idle = 0;
        while self.sum() > aim && self.step < STEPS && idle < 6 {
            self.step += 1;
            let e = error(self, self.step);
            let todo: Vec<usize> = (0..self.items.len()).filter(|i| !self.items[*i].still).collect();
            let made = crate::par::rows(todo.len() as u32, &|k| { let x = &self.items[todo[k as usize]]; x.climb(&x.now, e) });
            idle += 1;
            for (i, r) in todo.into_iter().zip(made) {
                let x = &mut self.items[i];
                match r {
                    Some(r) => {
                        x.before = Some(core::mem::replace(&mut x.now, r));
                        idle = 0;
                    }
                    None => {
                        x.before = None;
                        x.still = x.now.nt() <= x.least && !x.fades;
                    }
                }
            }
        }
        self.settle(aim);
        let mut left = aim - self.sum();
        let mut order: Vec<usize> = (0..self.items.len()).filter(|i| self.items[*i].before.is_some()).collect();
        order.sort_by(|a, b| self.items[*a].worth().total_cmp(&self.items[*b].worth()).then(a.cmp(b)));
        for i in order {
            let x = &mut self.items[i];
            let more = (x.before.as_ref().map_or(0, Rung::nt) - x.now.nt()) as f64 * x.copies as f64;
            if more <= left {
                left -= more;
                x.now = x.before.take().expect("刚查过");
            }
            x.before = None;
        }
    }

    fn settle(&mut self, aim: f64) {
        let (mut lo, mut hi) = (error(self, self.step.saturating_sub(1)).max(self.base * 0.3), error(self, self.step));
        for _ in 0..3 {
            let mid = (lo * hi).sqrt();
            let on: Vec<usize> = (0..self.items.len()).filter(|i| self.items[*i].before.is_some()).collect();
            let made = crate::par::rows(on.len() as u32, &|k| { let x = &self.items[on[k as usize]]; x.before.as_ref().and_then(|b| x.climb(b, mid)) });
            let nt = |i: usize, r: &Option<Rung>| r.as_ref().or(self.items[i].before.as_ref()).map_or(0, Rung::nt) as f64 - self.items[i].now.nt() as f64;
            let more: f64 = on.iter().zip(&made).map(|(i, r)| nt(*i, r) * self.items[*i].copies as f64).sum();
            let fits = self.sum() + more <= aim;
            for (i, r) in on.into_iter().zip(made) {
                let x = &mut self.items[i];
                match (fits, r) {
                    (true, Some(r)) => x.now = r,
                    (true, None) => x.now = x.before.take().expect("刚查过"),
                    (false, Some(r)) => x.before = Some(r),
                    (false, None) => {}
                }
            }
            if fits { hi = mid } else { lo = mid }
        }
    }

}
