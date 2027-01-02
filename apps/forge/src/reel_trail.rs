use crate::reel_cast::Cast;
use crate::reel_clean::Held;
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_trace::{Coat, coat::TRIS};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Default)]
pub struct Trail {
    pub time: f32,
    soft: BTreeMap<u32, Soft>,
    coats: BTreeMap<u32, Arc<Coat>>,
    lost: BTreeSet<u32>,
    runs: BTreeMap<u32, (u32, Vec<[V3; 3]>)>,
}

struct Soft {
    first: u32,
    pos: Vec<V3>,
    idx: Arc<Vec<u32>>,
    flow: Option<Vec<V3>>,
}

#[derive(Clone, Copy)]
pub enum Aim {
    Rigid,
    Lost,
    Near(V3, V3),
    Loose(V3),
}

fn spread(w: u32) -> [f32; 2] {
    [(w & 0xffff) as f32 / 65535.0, (w >> 16) as f32 / 65535.0]
}

impl Soft {
    fn mix(&self, l: &[V3], at: [u32; 2]) -> Option<(V3, V3)> {
        let t = at[0].checked_sub(self.first)? as usize * 3;
        let v = self.idx.get(t..t + 3)?;
        let p = [l.get(v[0] as usize)?, l.get(v[1] as usize)?, l.get(v[2] as usize)?].map(|p| *p);
        let [u, v] = spread(at[1]);
        Some((add(add(mul(p[0], 1.0 - u - v), mul(p[1], u)), mul(p[2], v)), norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), Y)))
    }
}

fn strand(c: &Coat, at: [u32; 2]) -> Option<V3> {
    let (part, n) = (at[0] as usize / TRIS, c.segs as usize);
    let i = part / n * (n + 1) + part % n;
    let (a, b) = (c.pts.get(i)?, c.pts.get(i + 1)?);
    let [u, v] = spread(at[1]);
    let k = if at[0] % 2 == 0 { v } else { u + v };
    Some(lerp([a[0], a[1], a[2]], [b[0], b[1], b[2]], k))
}

impl Trail {
    pub fn of(c: &Cast, t: f32, coats: &[Arc<Coat>], idx: &mut BTreeMap<u32, Arc<Vec<u32>>>) -> Result<Trail, ApiError> {
        let (at, mut shapes) = (c.at(t), c.shapes(t)?);
        let mut soft = BTreeMap::new();
        for (i, id) in c.ids.iter().enumerate() {
            let Some((pos, _)) = shapes.remove(id) else { continue };
            let m = &c.st.objs[id].mesh;
            if pos.len() != m.nv() {
                continue;
            }
            let idx = idx.entry(i as u32).or_insert_with(|| Arc::new(m.idx.clone())).clone();
            let flow = c.st.motions.get(id).and_then(|m| m.flow(t)).filter(|f| f.len() == pos.len());
            soft.insert(i as u32, Soft { first: c.sc.spans[i].0, pos: pos.iter().map(|p| at[i].point(*p)).collect(), idx, flow });
        }
        let runs: BTreeMap<u32, (u32, Vec<[V3; 3]>)> = c.streams(t).into_iter().map(|(i, v)| (i as u32, (c.sc.spans[i].0, v))).collect();
        let lost = c.loose().into_iter().filter(|i| !runs.contains_key(i)).collect();
        Ok(Trail { time: t, soft, coats: coats.iter().map(|c| (c.obj, c.clone())).collect(), lost, runs })
    }

    pub fn hairy(&self) -> bool {
        !self.coats.is_empty()
    }

    pub fn furry(&self, id: u32) -> bool {
        self.coats.contains_key(&id.wrapping_sub(1))
    }

    pub fn idle(&self) -> bool {
        self.soft.is_empty() && self.coats.is_empty() && self.lost.is_empty() && self.runs.is_empty()
    }
}

pub fn aim(me: &Held, q: &Held, i: usize, p: V3, n: V3) -> Aim {
    let (obj, at, a, b) = (me.fr.id[i].wrapping_sub(1), me.fr.spot[i], &me.trail, &q.trail);
    if a.lost.contains(&obj) {
        return Aim::Lost;
    }
    if let (Some(x), Some(y)) = (a.coats.get(&obj), b.coats.get(&obj)) {
        return match (strand(x, at), strand(y, at)) {
            (Some(x), Some(y)) => Aim::Loose(add(p, sub(y, x))),
            _ => Aim::Lost,
        };
    }
    if let Some((first, l)) = a.runs.get(&obj) {
        let Some(v) = at[0].checked_sub(*first).and_then(|k| l.get(k as usize)) else { return Aim::Lost };
        let [s, t] = spread(at[1]);
        return Aim::Near(madd(p, add(add(mul(v[0], 1.0 - s - t), mul(v[1], s)), mul(v[2], t)), b.time - a.time), n);
    }
    let Some(x) = a.soft.get(&obj) else { return Aim::Rigid };
    if let Some(v) = x.flow.as_ref().and_then(|f| x.mix(f, at)) {
        return Aim::Near(madd(p, v.0, b.time - a.time), n);
    }
    match (x.mix(&x.pos, at), b.soft.get(&obj).and_then(|y| y.mix(&y.pos, at))) {
        (Some(x), Some(y)) => Aim::Near(add(p, sub(y.0, x.0)), norm_or(add(n, sub(y.1, x.1)), n)),
        _ => Aim::Lost,
    }
}
