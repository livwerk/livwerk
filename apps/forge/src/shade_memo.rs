use crate::digest::{Hash, In, Out, Pack, Sink};
use crate::solid::{Memo, mark};
use crate::stage::{Obj, Stage};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::sync::{Arc, Mutex};
use std::collections::HashMap;

type Done = Arc<(Mesh, Vec<[f32; 3]>)>;

static DONE: Memo<Done> = Memo::new();
static MARKS: Memo<(u128, V3, V3, u128)> = Memo::new();

pub fn trim() {
    SAMPLES.trim(3);
    DONE.trim(3);
    MARKS.trim(3);
}

fn wide(h: &mut Hash, k: u128) {
    (0..4).for_each(|i| h.word((k >> (i * 32)) as u32));
}

pub fn form(st: &Stage, id: &String, o: &Obj) -> (u128, V3, V3, u128) {
    MARKS.of(st.objs.digest_of(id).unwrap_or(0), || {
        let ((l, h), m, mut s) = (o.mesh.bounds(), mark(&o.mesh), Hash::default());
        wide(&mut s, m);
        o.mesh.nrm.put(&mut s);
        (m, l, h, s.end())
    })
}

pub type Spot = (V3, V3, u128, u32);

pub fn round(st: &Stage, l: &[(&String, &Obj)], who: impl Fn(usize) -> u32) -> Option<crate::rays::Near> {
    let forms = crate::par::rows(l.len() as u32, &|i| form(st, l[i as usize].0, l[i as usize].1).0);
    crate::rays::Around::of(&l.iter().zip(forms).enumerate().map(|(k, (x, f))| (x.1, who(k), f)).collect::<Vec<_>>())
}

pub fn spots(st: &Stage, around: &[(&String, &Obj)]) -> Vec<Spot> {
    crate::par::rows(around.len() as u32, &|i| {
        let (id, o) = around[i as usize];
        let (m, lo, hi, _) = form(st, id, o);
        o.places().iter().map(|x| {
            let (l, h) = crate::rays::placed_bounds(*x, lo, hi);
            let mut s = Hash::default();
            s.word(crate::rays::separate(o) as u32);
            s.word(o.mesh.nv() as u32);
            wide(&mut s, m);
            x.put(&mut s);
            (l, h, s.end(), i)
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect()
}

type Values = HashMap<u128, f32>;
static SAMPLES: Memo<Arc<Values>> = Memo::new();

fn previous(key: u128) -> Option<Arc<Values>> {
    SAMPLES.get(key).or_else(|| {
        let bytes = crate::keep::shared()?.load(key, "h")?;
        let mut r = In(&bytes);
        let mut map = Values::with_capacity(bytes.len() / 20);
        while !r.0.is_empty() {
            let hash = u128::from_le_bytes(r.take(16)?.try_into().ok()?);
            map.insert(hash, f32::get(&mut r)?);
        }
        Some(Arc::new(map))
    })
}

#[derive(Clone, Copy)]
pub struct Local {
    pub size: f32,
    pub reach: f32,
    bias: f32,
    lo: V3,
    hi: V3,
}

impl Local {
    fn new(x: Xf, lo: V3, hi: V3, fraction: f32) -> Self {
        let [a, b, c] = sub(hi, lo);
        let size = [b, -b].into_iter().flat_map(|y| [c, -c].map(|z| len(x.dir([a, y, z])))).fold(1e-9f32, f32::max);
        let thin = [a * len(x.x), b * len(x.y), c * len(x.z)].into_iter().filter(|v| *v > 0.0).fold(size, f32::min);
        let (lo, hi) = crate::rays::placed_bounds(x, lo, hi);
        let precision = 4.0 * f32::EPSILON * len(vmax(lo.map(f32::abs), hi.map(f32::abs)));
        let bias = (size * 0.0003).min(thin * 0.025).max(precision);
        Self { size, reach: (size * fraction).max(precision), bias, lo, hi }
    }

    pub fn origin(self, p: V3, n: V3) -> V3 {
        madd(p, n, self.bias)
    }
}

pub struct Area {
    pub local: Local,
    base: u128,
    pub key: u128,
    near: Option<Vec<Spot>>,
    radius: f32,
}

impl Area {
    fn new(mut s: Hash, local: Local, contact: bool, boxes: impl Iterator<Item = Spot>) -> Self {
        let Local { size, reach, bias, lo, hi } = local;
        for v in [size, reach, bias] { v.put(&mut s); }
        let base = s.end();
        let radius = reach * 1.001 + bias + 32.0 * f32::EPSILON * (len(lo) + len(hi) + size);
        let (l, h) = (sub(lo, [radius; 3]), add(hi, [radius; 3]));
        let mut near: Vec<_> = boxes.filter(|b| (0..3).all(|q| b.0[q] <= h[q] && b.1[q] >= l[q])).collect();
        near.sort_unstable_by_key(|b| b.2);
        let mut s = Hash::default();
        s.text("area-3");
        wide(&mut s, base);
        for b in &near { wide(&mut s, b.2); }
        Self { local, base, key: s.end(), near: (contact || near.len() <= 512).then_some(near), radius }
    }

    fn covers(&self, p: V3, b: &Spot) -> bool {
        let delta = sub(vmax(b.0, vmin(b.1, p)), p);
        dot(delta, delta) <= self.radius * self.radius
    }

    pub fn details(&self, step: f32) -> Vec<(V3, V3)> {
        let pad = [step * 0.75; 3];
        self.near.iter().flatten().filter(|b| {
            if (b.0, b.1) == (self.local.lo, self.local.hi) { return false; }
            let mut extent = sub(b.1, b.0);
            extent.sort_unstable_by(f32::total_cmp);
            extent[1] < step * 5.0
        }).map(|b| (sub(b.0, pad), add(b.1, pad))).collect()
    }

    pub fn possible(&self, p: V3) -> bool {
        self.near.as_ref().is_none_or(|near| near.iter().any(|b| self.covers(p, b)))
    }

    pub fn samples(&self) -> Samples<'_> {
        Samples { area: self, old: self.near.as_ref().filter(|v| v.len() <= 512).and_then(|_| previous(self.base)), next: std::array::from_fn(|_| Mutex::new(Vec::new())) }
    }
}

pub struct Samples<'a> {
    area: &'a Area,
    old: Option<Arc<Values>>,
    next: [Mutex<Vec<(u128, f32)>>; 32],
}

impl Samples<'_> {
    pub fn many(&self, l: &[(V3, V3)], cast: impl FnOnce(&[(V3, V3)]) -> Vec<f32>) -> Vec<f32> {
        let Some(near) = self.area.near.as_ref().filter(|v| v.len() <= 512) else { return cast(l) };
        let keys: Vec<u128> = l.iter().map(|(p, n)| {
            let mut s = Hash::default();
            p.put(&mut s);
            n.put(&mut s);
            for b in near {
                if self.area.covers(*p, b) { wide(&mut s, b.2); }
            }
            s.end()
        }).collect();
        let mut out: Vec<Option<f32>> = keys.iter().map(|k| self.old.as_ref().and_then(|m| m.get(k)).copied()).collect();
        let lost: Vec<usize> = (0..l.len()).filter(|i| out[*i].is_none()).collect();
        let got = if lost.is_empty() { Vec::new() } else { cast(&lost.iter().map(|i| l[*i]).collect::<Vec<_>>()) };
        lost.iter().zip(got).for_each(|(i, v)| out[*i] = Some(v));
        keys.iter().zip(out).map(|(key, v)| {
            let value = v.unwrap_or(0.0);
            if let Ok(mut part) = self.next[*key as usize % 32].lock() {
                if part.len() < 8192 { part.push((*key, value)); }
            }
            value
        }).collect()
    }

    pub fn save(self) {
        let map: Values = self.next.into_iter().flat_map(|m| m.into_inner().unwrap_or_default()).collect();
        if map.is_empty() { return; }
        if let Some(k) = crate::keep::shared() {
            let mut out = Out(Vec::with_capacity(map.len() * 20));
            for (key, value) in &map {
                out.0.extend_from_slice(&key.to_le_bytes());
                value.put(&mut out);
            }
            k.save(self.area.base, "h", &out.0);
        }
        SAMPLES.put(self.area.base, Arc::new(map));
    }
}

pub fn touch(st: &Stage, id: &String, how: &str, boxes: impl Iterator<Item = Spot>) -> Option<Area> {
    let mut s = Hash::default();
    s.text("contact-3");
    s.text(how);
    let o = &st.objs[id];
    let (_, lo, hi, hash) = form(st, id, o);
    wide(&mut s, hash);
    o.xf.put(&mut s);
    let area = Area::new(s, Local::new(o.xf, lo, hi, 0.15), true, boxes);
    area.near.as_ref().is_some_and(|v| !v.is_empty()).then_some(area)
}

pub fn keys(st: &Stage, ids: &[String], around: &[(&String, &Obj)], how: &str, wear: impl Fn(&str) -> f32 + Sync) -> Vec<Area> {
    let boxes = spots(st, around);
    crate::par::rows(ids.len() as u32, &|i| {
        let o = &st.objs[&ids[i as usize]];
        let (_, l, h, _) = form(st, &ids[i as usize], o);
        let x = o.places()[0];
        let local = Local::new(x, l, h, 0.18);
        let mut s = Hash::default();
        s.text("shade-5");
        s.text(how);
        let bare = Mesh { mats: o.mesh.mats.iter().map(|_| String::new()).collect(), ..o.mesh.clone() };
        bare.put(&mut s);
        for mat in &o.mesh.mats { wear(mat).put(&mut s); }
        x.put(&mut s);
        Area::new(s, local, false, boxes.iter().copied())
    })
}

pub fn had(key: u128) -> Option<Done> {
    DONE.get(key).or_else(|| {
        let b = crate::keep::shared()?.load(key, "h")?;
        let mut r = In(&b);
        let d = Arc::new((Pack::get(&mut r)?, Pack::get(&mut r)?));
        DONE.put(key, d.clone());
        Some(d)
    })
}

pub fn keep(key: u128, d: Done) {
    if let Some(k) = crate::keep::shared() {
        let mut o = Out::default();
        d.0.put(&mut o);
        d.1.put(&mut o);
        k.save(key, "h", &o.0);
    }
    DONE.put(key, d);
}
