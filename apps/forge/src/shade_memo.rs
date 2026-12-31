use crate::digest::{Hash, In, Out, Pack, Sink};
use crate::solid::{Memo, mark};
use crate::stage::{Obj, Stage};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::sync::Arc;

type Done = Arc<(Mesh, Vec<[f32; 3]>)>;

static DONE: Memo<Done> = Memo::new();
static MARKS: Memo<(u128, V3, V3, u128)> = Memo::new();

pub fn trim() {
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
            let (l, h) = (0..8).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), k| { let p = x.point([0, 1, 2].map(|c| if k >> c & 1 == 0 { lo[c] } else { hi[c] })); (vmin(a, p), vmax(b, p)) });
            let mut s = Hash::default();
            wide(&mut s, m);
            x.put(&mut s);
            (l, h, s.end(), i)
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect()
}

pub fn touch(st: &Stage, id: &String, others: &[&Spot], diag: f32) -> u128 {
    let mut s = Hash::default();
    s.text("contact");
    s.word(diag.to_bits());
    let o = &st.objs[id];
    wide(&mut s, form(st, id, o).3);
    o.xf.put(&mut s);
    let mut near: Vec<u128> = others.iter().map(|b| b.2).collect();
    near.sort();
    near.iter().for_each(|k| wide(&mut s, *k));
    s.end()
}

pub fn keys(st: &Stage, ids: &[String], around: &[(&String, &Obj)], how: &str) -> Vec<u128> {
    let boxes = spots(st, around);
    let (lo, hi) = boxes.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), x| (vmin(a, x.0), vmax(b, x.1)));
    let diag = dist(lo, hi);
    crate::par::rows(ids.len() as u32, &|i| {
        let o = &st.objs[&ids[i as usize]];
        let (_, l, h, _) = form(st, &ids[i as usize], o);
        let x = o.places()[0];
        let (l, h) = (0..8).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), k| { let p = x.point([0, 1, 2].map(|c| if k >> c & 1 == 0 { l[c] } else { h[c] })); (vmin(a, p), vmax(b, p)) });
        let reach = [(diag * 0.12).min(dist(l, h) * 0.6).max(diag * 0.01) * 1.02; 3];
        let (l, h) = (sub(l, reach), add(h, reach));
        let mut s = Hash::default();
        s.text(how);
        s.word(diag.to_bits());
        let bare = Mesh { mats: o.mesh.mats.iter().map(|_| String::new()).collect(), ..o.mesh.clone() };
        bare.put(&mut s);
        x.put(&mut s);
        let mut near: Vec<u128> = boxes.iter().filter(|b| (0..3).all(|k| b.0[k] <= h[k] && b.1[k] >= l[k])).map(|b| b.2).collect();
        near.sort();
        near.iter().for_each(|k| wide(&mut s, *k));
        s.end()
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
