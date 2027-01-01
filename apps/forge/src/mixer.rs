use crate::args;
use crate::clip::{Chan, Clip};
use crate::goals::{Goal, Span, Spring, settle};
use crate::q::{self, Q};
use crate::rig::{Local, Rig};
use crate::stage::Stage;
use engine_api::{ApiError, Value};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

pub type Weights = BTreeMap<String, Vec<(String, f32)>>;
pub type Poses = BTreeMap<String, Vec<Local>>;

pub fn ease(name: &str, u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    match name {
        "linear" => u,
        "in" => u * u,
        "out" => 1.0 - (1.0 - u) * (1.0 - u),
        "back" => 1.0 + 2.7 * (u - 1.0) * (u - 1.0) * (u - 1.0) + 1.7 * (u - 1.0) * (u - 1.0),
        "step" => if u < 1.0 { 0.0 } else { 1.0 },
        _ => u * u * (3.0 - 2.0 * u),
    }
}

#[derive(Clone, Copy, Default)]
struct Cell<T> {
    v: T,
    a: f32,
}

impl<T: Copy> Cell<T> {
    fn over(&mut self, v: T, w: f32, mix: impl Fn(T, T, f32) -> T) {
        let a = w + self.a * (1.0 - w);
        if a.abs() > 1e-9 {
            self.v = if self.a <= 0.0 { v } else { mix(self.v, v, w / a) };
        }
        self.a = a;
    }

    fn sum(&mut self, v: T, w: f32, mix: impl Fn(T, T, f32) -> T) {
        let a = self.a + w;
        if a > 1e-9 {
            self.v = if self.a <= 0.0 { v } else { mix(self.v, v, w / a) };
            self.a = a;
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Joint {
    t: Cell<V3>,
    r: Cell<Q>,
    s: Cell<V3>,
}

type Row = (Option<V3>, Option<Q>, Option<V3>);

struct Part {
    clip: String,
    at: f32,
    bones: Vec<Option<usize>>,
    faces: Vec<Vec<String>>,
}

struct Play {
    rig: String,
    parts: Vec<Part>,
    by: Vec<(f32, f32)>,
    phase: Vec<f32>,
    at: f32,
    span: Span,
    speed: f32,
    from: f32,
    round: bool,
    weight: Vec<(f32, f32)>,
    add: bool,
    own: bool,
    mask: Vec<bool>,
}

pub struct Mixer {
    layers: BTreeMap<i64, Vec<Play>>,
    goals: Vec<Goal>,
    springs: Vec<Spring>,
    pub rigs: Vec<String>,
    pub faces: Vec<String>,
}

const TICK: f32 = 1.0 / 60.0;

fn pairs(v: &Value, d: f32) -> Vec<(f32, f32)> {
    match v.as_array() {
        Some(l) if !l.is_empty() => l.iter().map(|k| (k[0].as_f64().unwrap_or(0.0) as f32, k[1].as_f64().unwrap_or(0.0) as f32)).collect(),
        _ => vec![(0.0, v.as_f64().map_or(d, |x| x as f32))],
    }
}

fn faces(st: &Stage, c: &Clip, ids: &[String]) -> Vec<Vec<String>> {
    c.morph.iter().map(|t| {
        if ids.is_empty() || ids.contains(&t.obj) {
            return vec![t.obj.clone()];
        }
        ids.iter().filter(|i| st.objs.get(*i).is_some_and(|o| t.names.iter().any(|n| o.mesh.morph(n).is_some()))).cloned().collect()
    }).collect()
}

impl Play {
    fn read(st: &Stage, x: &Value) -> Result<Play, ApiError> {
        let ids = args::strs(x, "ids");
        let list: Vec<(f32, String)> = match x["tree"].as_array() {
            Some(l) => l.iter().map(|k| (k[0].as_f64().unwrap_or(0.0) as f32, k[1].as_str().unwrap_or_default().to_string())).collect(),
            None => vec![(0.0, args::s(x, "clip", "").to_string())],
        };
        let mut parts = Vec::new();
        let mut rig = args::s(x, "rig", "").to_string();
        for (at, name) in list {
            let c = st.clip(&name)?;
            if rig.is_empty() {
                rig = c.rig.clone();
            }
            let own = if c.rig.is_empty() { None } else { Some(st.rig(&rig)?) };
            parts.push(Part { clip: name, at, bones: c.tracks.iter().map(|t| own.and_then(|r| r.find(&t.bone))).collect(), faces: faces(st, c, &ids) });
        }
        let at = args::f(x, "at", 0.0);
        let mut p = Play {
            mask: match st.rigs.get(&rig) {
                Some(r) if x["bones"].is_array() => { let l = args::strs(x, "bones"); r.bones.iter().map(|b| l.contains(&b.name)).collect() }
                _ => Vec::new(),
            },
            rig, parts, by: pairs(&x["by"], 0.0), phase: Vec::new(), at, span: Span::read(x),
            speed: args::f(x, "speed", 1.0), from: args::f(x, "from", 0.0), round: args::b(x, "loop", false),
            weight: pairs(&x["weight"], 1.0), add: args::b(x, "add", false), own: args::b(x, "own", false),
        };
        if p.parts.len() > 1 {
            let n = ((p.by.last().map_or(0.0, |k| k.0) - at).max(0.0) / TICK).ceil() as usize + 1;
            let mut sum = p.from;
            for i in 0..=n.min(1 << 20) {
                p.phase.push(sum);
                sum += TICK * p.speed / p.beat(st, p.value(at + (i as f32 + 0.5) * TICK))?;
            }
        }
        Ok(p)
    }

    fn value(&self, t: f32) -> f32 {
        crate::clip::lerp_keys(&self.by, t)
    }

    fn near(&self, v: f32) -> (usize, usize, f32) {
        let i = self.parts.partition_point(|p| p.at <= v);
        if i == 0 || i >= self.parts.len() {
            let k = i.saturating_sub(1);
            return (k, k, 0.0);
        }
        let (a, b) = (self.parts[i - 1].at, self.parts[i].at);
        (i - 1, i, if b > a { (v - a) / (b - a) } else { 1.0 })
    }

    fn beat(&self, st: &Stage, v: f32) -> Result<f32, ApiError> {
        let (i, j, k) = self.near(v);
        let (a, b) = (st.clip(&self.parts[i].clip)?.duration, st.clip(&self.parts[j].clip)?.duration);
        let (a, b) = (if a > 1e-4 { a } else { b }, if b > 1e-4 { b } else { a });
        Ok((a + (b - a) * k).max(1e-3))
    }

    fn power(&self, t: f32) -> f32 {
        self.span.power(t) * crate::clip::lerp_keys(&self.weight, t)
    }

    fn now(&self, st: &Stage, t: f32) -> Result<Vec<(usize, f32, f32)>, ApiError> {
        if self.parts.len() == 1 {
            let d = st.clip(&self.parts[0].clip)?.duration;
            let s = self.from + (t - self.at) * self.speed;
            let s = if self.round && d > 1e-6 { s.rem_euclid(d) } else if self.speed < 0.0 { (d + s).clamp(0.0, d) } else { s.clamp(0.0, d) };
            return Ok(vec![(0, s, 1.0)]);
        }
        let (i, j, k) = self.near(self.value(t));
        let q = ((t - self.at) / TICK).max(0.0);
        let n = self.phase.len() - 1;
        let x = q.min(n as f32);
        let c = (x as usize).min(n.saturating_sub(1));
        let head = self.phase[c] + (self.phase[(c + 1).min(n)] - self.phase[c]) * (x - c as f32);
        let phase = head + (q - x) * TICK * self.speed / self.beat(st, self.value(f32::MAX))?;
        let at = |p: usize| -> Result<f32, ApiError> { Ok(phase.rem_euclid(1.0) * st.clip(&self.parts[p].clip)?.duration) };
        Ok(if i == j { vec![(i, at(i)?, 1.0)] } else { vec![(i, at(i)?, 1.0 - k), (j, at(j)?, k)] })
    }

    fn sample(&self, st: &Stage, rig: &Rig, t: f32) -> Result<Vec<Row>, ApiError> {
        let now = self.now(st, t)?;
        let mut acc = vec![Joint::default(); rig.bones.len()];
        for (k, s, w) in &now {
            let p = &self.parts[*k];
            for (tr, b) in st.clip(&p.clip)?.tracks.iter().zip(&p.bones) {
                let Some(b) = b.filter(|b| self.mask.get(*b).copied().unwrap_or(true)) else { continue };
                let v = tr.at(*s);
                let (j, v3) = (&mut acc[b], [v[0], v[1], v[2]]);
                match tr.chan {
                    Chan::T => j.t.sum(v3, *w, lerp),
                    Chan::R => j.r.sum(q::normalize(v), *w, q::slerp),
                    Chan::S => j.s.sum(v3, *w, lerp),
                }
            }
        }
        Ok(acc.iter().zip(&rig.bones).map(|(j, b)| ((j.t.a > 0.0).then(|| lerp(b.t, j.t.v, j.t.a)), (j.r.a > 0.0).then(|| q::slerp(b.r, j.r.v, j.r.a)), (j.s.a > 0.0).then(|| lerp(b.s, j.s.v, j.s.a)))).collect())
    }

    fn inside(&self, b: usize) -> bool {
        self.mask.get(b).copied().unwrap_or(true)
    }
}

impl Mixer {
    pub fn new(st: &Stage, a: &Value) -> Result<Mixer, ApiError> {
        let mut layers: BTreeMap<i64, Vec<Play>> = BTreeMap::new();
        let (mut goals, mut springs) = (Vec::new(), Vec::new());
        for x in a.as_array().into_iter().flatten() {
            match x["kind"].as_str() {
                Some("goal" | "look") => { goals.push(Goal::read(st, x)?); continue }
                Some("spring") => { springs.push(Spring::read(st, x)?); continue }
                _ => {}
            }
            layers.entry(x["layer"].as_i64().unwrap_or(0)).or_default().push(Play::read(st, x)?);
        }
        layers.values_mut().for_each(|l| l.sort_by(|a, b| a.at.total_cmp(&b.at)));
        let all = || layers.values().flatten();
        let mut rigs: Vec<String> = all().map(|p| p.rig.clone()).filter(|r| !r.is_empty()).chain(goals.iter().map(|g: &Goal| g.rig.clone())).chain(springs.iter().map(|g: &Spring| g.rig.clone())).collect();
        let mut faces: Vec<String> = all().flat_map(|p| &p.parts).flat_map(|p| p.faces.iter().flatten().cloned()).collect();
        [&mut rigs, &mut faces].into_iter().for_each(|l| { l.sort(); l.dedup(); });
        Ok(Mixer { layers, goals, springs, rigs, faces })
    }

    pub fn idle(&self) -> bool {
        self.layers.is_empty() && self.goals.is_empty() && self.springs.is_empty()
    }

    pub fn pose(&self, st: &Stage, name: &str, t: f32) -> Result<Vec<Local>, ApiError> {
        let mut out = self.firm(st, name, t)?;
        for s in self.springs.iter().filter(|s| s.rig == name) {
            s.sway(st.rig(name)?, &mut out, t, &|t| self.firm(st, name, t))?;
        }
        Ok(out)
    }

    fn firm(&self, st: &Stage, name: &str, t: f32) -> Result<Vec<Local>, ApiError> {
        let mut out = self.layered(st, name, t)?;
        let own: Vec<&Goal> = self.goals.iter().filter(|g| g.rig == name).collect();
        if !own.is_empty() {
            settle(&own, st.rig(name)?, &mut out, t);
        }
        Ok(out)
    }

    fn layered(&self, st: &Stage, name: &str, t: f32) -> Result<Vec<Local>, ApiError> {
        let rig = st.rig(name)?;
        let rest = rig.rest_local();
        let mut out = rest.clone();
        for list in self.layers.values() {
            let mut lay = vec![Joint::default(); out.len()];
            let mut more = Vec::new();
            for p in list.iter().filter(|p| p.rig == name) {
                let w = p.power(t);
                if w == 0.0 {
                    continue;
                }
                let rows = p.sample(st, rig, t)?;
                if p.add {
                    more.push((rows, w));
                    continue;
                }
                for (_, (j, (x, r, s))) in lay.iter_mut().zip(rows).enumerate().filter(|(b, _)| p.inside(*b)) {
                    let keep = if p.own { 1.0 } else { 1.0 - w };
                    match x { Some(v) => j.t.over(v, w, lerp), None => j.t.a *= keep }
                    match r { Some(v) => j.r.over(v, w, q::slerp), None => j.r.a *= keep }
                    match s { Some(v) => j.s.over(v, w, lerp), None => j.s.a *= keep }
                }
            }
            for (o, j) in out.iter_mut().zip(&lay) {
                if j.t.a != 0.0 { o.0 = lerp(o.0, j.t.v, j.t.a) }
                if j.r.a != 0.0 { o.1 = q::normalize(q::slerp(o.1, j.r.v, j.r.a)) }
                if j.s.a != 0.0 { o.2 = lerp(o.2, j.s.v, j.s.a) }
            }
            for (rows, w) in more {
                for (b, (x, r, s)) in rows.into_iter().enumerate() {
                    let (o, rest) = (&mut out[b], &rest[b]);
                    if let Some(v) = x { o.0 = madd(o.0, sub(v, rest.0), w) }
                    if let Some(v) = r { o.1 = q::normalize(q::mul(o.1, q::slerp(q::QID, q::normalize(q::mul(crate::ik::conj(rest.1), v)), w))) }
                    if let Some(v) = s { o.2 = core::array::from_fn(|k| o.2[k] * (1.0 + (v[k] / rest.2[k].max(1e-6) - 1.0) * w)) }
                }
            }
        }
        Ok(out)
    }

    pub fn face(&self, st: &Stage, t: f32) -> Result<Weights, ApiError> {
        let mut out: BTreeMap<(String, String), f32> = BTreeMap::new();
        let rest = |o: &str, n: &str| st.objs.get(o).and_then(|o| o.mesh.morphs.iter().find(|m| m.name == n).map(|m| m.weight)).unwrap_or(0.0);
        for list in self.layers.values() {
            let mut lay: BTreeMap<(String, String), Cell<f32>> = BTreeMap::new();
            for p in list {
                let w = p.power(t);
                if w == 0.0 {
                    continue;
                }
                let mut now: BTreeMap<(String, String), Cell<f32>> = BTreeMap::new();
                for (k, s, part) in p.now(st, t)? {
                    let own = &p.parts[k];
                    for (tr, who) in st.clip(&own.clip)?.morph.iter().zip(&own.faces) {
                        for (n, v) in tr.names.iter().zip(tr.at(s)) {
                            for o in who {
                                let c = now.entry((o.clone(), n.clone())).or_default();
                                c.sum(v, part, |a, b, k| a + (b - a) * k);
                            }
                        }
                    }
                }
                if p.add {
                    now.into_iter().for_each(|(k, c)| { let was = rest(&k.0, &k.1); *out.entry(k).or_insert(was) += c.v * w; });
                    continue;
                }
                if !p.own {
                    lay.iter_mut().filter(|(k, _)| !now.contains_key(k) && p.parts.iter().any(|x| x.faces.iter().flatten().any(|o| *o == k.0))).for_each(|(_, c)| c.a *= 1.0 - w);
                }
                now.into_iter().for_each(|(k, c)| lay.entry(k).or_default().over(c.v, w, |a, b, k| a + (b - a) * k));
            }
            for (k, c) in lay {
                let was = rest(&k.0, &k.1);
                let o = out.entry(k).or_insert(was);
                *o += (c.v - *o) * c.a;
            }
        }
        let mut by = Weights::new();
        out.into_iter().for_each(|((o, n), v)| by.entry(o).or_default().push((n, v)));
        Ok(by)
    }

    pub fn poses(&self, st: &Stage, t: f32) -> Result<Poses, ApiError> {
        self.rigs.iter().map(|r| Ok((r.clone(), self.pose(st, r, t)?))).collect()
    }
}
