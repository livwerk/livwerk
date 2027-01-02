use crate::fur::Fur;
use crate::fur_comb::Level;
use crate::stage::Stage;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, Coat};
use std::collections::BTreeMap;
use std::sync::Arc;

pub type Shapes = BTreeMap<String, (Vec<V3>, Vec<V3>)>;

pub struct Worn {
    pub fur: Arc<Fur>,
    pub level: Level,
    pub mat: u32,
    pub obj: u32,
}

const ROOM: f32 = 1500.0 * 1_048_576.0;

fn bulk(l: &[Worn]) -> f32 {
    l.iter().map(|w| w.level.count as f32 * ((w.level.segs as f32 + 1.0) * 80.0 + 8.0 + w.level.segs as f32 * 336.0)).sum()
}

fn nearest(f: &Fur, cams: &[Camera], h: u32) -> f32 {
    let (lo, hi) = f.rest.bounds();
    let grow = [f.want.length; 3];
    let (lo, hi) = (sub(lo, grow), add(hi, grow));
    cams.iter().map(|c| {
        let q = vmax(lo, vmin(hi, c.pos));
        match c.ortho {
            Some(o) => 2.0 * o / h as f32,
            None => 2.0 * c.tan_half * dist(q, c.pos).max(0.02 * len(sub(hi, lo))) / h as f32,
        }
    }).fold(f32::INFINITY, f32::min)
}

pub fn wear(list: Vec<(Arc<Fur>, u32, u32)>, cams: &[Camera], h: u32, fine: f32) -> Vec<Worn> {
    let dress = |fine: f32| -> Vec<Worn> { list.iter().map(|(f, mat, obj)| Worn { level: f.level(nearest(f, cams, h), fine), fur: f.clone(), mat: *mat, obj: *obj }).collect() };
    let mut l = dress(fine);
    for _ in 0..3 {
        let over = bulk(&l) / ROOM;
        if over <= 1.0 {
            break;
        }
        for w in &mut l {
            w.level.wide *= over * 1.02;
            w.level.count = ((w.fur.roots.len() as f32 / w.level.wide) as usize).clamp(64, w.fur.roots.len());
        }
    }
    l
}

pub fn skin(st: &Stage, f: &Fur, shapes: &Shapes, at: &dyn Fn(&str) -> Xf) -> Vec<V3> {
    let mut out = Vec::with_capacity(f.rest.nv());
    let mut from = 0;
    for (id, n) in &f.on {
        let x = at(id);
        match shapes.get(id).filter(|s| s.0.len() == *n && st.objs.contains_key(id)) {
            Some(s) => out.extend(s.0.iter().map(|p| x.point(*p))),
            None => out.extend(f.rest.pos[from..from + n].iter().map(|p| x.point(*p))),
        }
        from += n;
    }
    out
}

pub fn soak(st: &Stage, f: &Fur, t: f32) -> Vec<f32> {
    if !f.on.iter().any(|(id, _)| st.wets.contains_key(id)) {
        return Vec::new();
    }
    let mut l: Vec<f32> = f.on.iter().flat_map(|(id, n)| st.wets.get(id).map(|w| w.at(t)).filter(|l| l.len() == *n).unwrap_or_else(|| vec![0.0; *n])).collect();
    for _ in 0..3 {
        let mut sum: Vec<(f32, f32)> = l.iter().map(|x| (*x, 1.0)).collect();
        for t in f.rest.idx.chunks_exact(3) {
            let all: f32 = t.iter().map(|v| l[*v as usize]).sum();
            t.iter().for_each(|v| { let s = &mut sum[*v as usize]; *s = (s.0 + all / 3.0, s.1 + 1.0); });
        }
        l = sum.into_iter().map(|(s, n)| s / n).collect();
    }
    l
}

pub fn coats(st: &Stage, l: &[Worn], shapes: &Shapes, at: &dyn Fn(&str) -> Xf, t: f32) -> Vec<Coat> {
    l.iter().map(|w| w.fur.coat(&skin(st, &w.fur, shapes, at), t, &w.level, (w.mat, w.obj), &soak(st, &w.fur, t))).collect()
}

pub fn tell(l: &[Worn], list: &[String]) -> engine_api::Value {
    l.iter().map(|w| engine_api::json!({"id": list.get(w.obj as usize), "strands": w.level.count, "of": w.fur.roots.len(), "segs": w.level.segs, "widen": (w.level.wide * 100.0).round() / 100.0, "mb": (bulk(std::slice::from_ref(w)) / 1_048_576.0).round()})).collect()
}
