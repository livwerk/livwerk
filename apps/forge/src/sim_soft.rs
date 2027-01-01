use crate::args;
use crate::sim::num;
use engine_api::Value;
use engine_core_mesh::v::*;
use engine_core_sim::cloth::Pin;

pub struct Soft {
    pub id: String,
    pub class: Vec<u32>,
    pub lead: usize,
    pub at: f32,
    pub push: V3,
    pub turn: V3,
    pub live: bool,
    pub wall: Option<u32>,
    pub until: f32,
    pub landed: Option<f32>,
    pub calm: Option<f32>,
    pub worst: [f32; 3],
}

impl Soft {
    pub fn new(id: &str, class: Vec<u32>, lead: usize, c: &Value) -> Soft {
        Soft { id: id.into(), class, lead, at: args::f(c, "at", 0.0).max(0.0), push: num(c, "push"), turn: num(c, "turn"), live: false, wall: None, until: f32::MAX, landed: None, calm: None, worst: [1.0, 1.0, 0.0] }
    }
}

pub fn held(pos: &[V3], hold: &Value) -> Vec<(usize, V3)> {
    let one = std::slice::from_ref(hold);
    let (lo, hi) = pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let big = dist(lo, hi);
    let mut out: Vec<(usize, V3)> = Vec::new();
    for h in hold.as_array().map_or(one, |l| l.as_slice()).iter().filter(|h| h.is_object()) {
        if h["corners"] == true {
            let mut axes = [0usize, 1, 2];
            axes.sort_by(|a, b| (hi[*b] - lo[*b]).total_cmp(&(hi[*a] - lo[*a])));
            let edge = |p: &V3, k: usize| (p[k] - lo[k]).min(hi[k] - p[k]) < (hi[k] - lo[k]) * 0.03;
            out.extend(pos.iter().enumerate().filter(|(_, p)| edge(p, axes[0]) && edge(p, axes[1])).map(|(i, p)| (i, *p)));
        } else if h["dir"].is_array() {
            let d = num(h, "dir");
            let top = pos.iter().map(|p| dot(*p, d)).fold(f32::MIN, f32::max);
            out.extend(pos.iter().enumerate().filter(|(_, p)| dot(**p, d) > top - big * 0.008).map(|(i, p)| (i, *p)));
        } else {
            let q = num(h, "at");
            let near = pos.iter().map(|p| dist(*p, q)).fold(f32::MAX, f32::min);
            out.extend(pos.iter().enumerate().filter(|(_, p)| dist(**p, q) <= near + big * 0.012).map(|(i, p)| (i, *p)));
        }
    }
    out.sort_by_key(|x| x.0);
    out.dedup_by_key(|x| x.0);
    out
}

pub fn pins(pos: &[V3], hold: &Value, mut lead: impl FnMut(&str) -> Option<u32>) -> Vec<Pin> {
    hold.as_array().into_iter().flatten().map(|h| Pin {
        who: held(pos, h).into_iter().map(|(i, p)| (i as u32, p)).collect(),
        from: args::f(h, "from", 0.0),
        until: args::f(h, "until", f32::MAX),
        lead: h["by"].as_str().and_then(&mut lead),
        on: false,
    }).collect()
}
