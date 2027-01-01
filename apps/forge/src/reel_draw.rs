use crate::args;
use crate::reel_skin::Rows;
use crate::stage::Stage;
use engine_api::{ApiError, Value};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

enum Way {
    Path { line: Vec<V3>, sum: Vec<f32>, tip: f32, own: Vec<(f32, V3)> },
    Side { axis: V3, lo: f32, hi: f32 },
}

struct Draw {
    who: String,
    rows: Rows,
    way: Way,
}

pub struct Draws(Vec<Draw>);

type Shapes = BTreeMap<String, (Vec<V3>, Vec<V3>)>;

fn spot(line: &[V3], sum: &[f32], s: f32) -> V3 {
    let i = sum.partition_point(|x| *x <= s).clamp(1, sum.len() - 1);
    lerp(line[i - 1], line[i], ((s - sum[i - 1]) / (sum[i] - sum[i - 1]).max(1e-9)).clamp(0.0, 1.0))
}

fn near(line: &[V3], sum: &[f32], p: V3) -> (f32, V3) {
    let mut best = (f32::MAX, 0.0, p);
    for (i, w) in line.windows(2).enumerate() {
        let d = sub(w[1], w[0]);
        let k = (dot(sub(p, w[0]), d) / dot(d, d).max(1e-12)).clamp(0.0, 1.0);
        let c = lerp(w[0], w[1], k);
        let far = dist(p, c);
        if far < best.0 {
            best = (far, sum[i] + (sum[i + 1] - sum[i]) * k, sub(p, c));
        }
    }
    (best.1, best.2)
}

fn placed(st: &Stage, id: &str) -> (Vec<V3>, Vec<V3>) {
    let o = &st.objs[id];
    let x = o.places()[0];
    (o.mesh.pos.iter().map(|p| x.point(*p)).collect(), o.mesh.nrm.iter().map(|n| x.normal(*n)).collect())
}

impl Draws {
    pub fn new(st: &Stage, ids: &[String], a: &Value) -> Result<Draws, ApiError> {
        let mut out = Vec::new();
        for x in a.as_array().into_iter().flatten() {
            for who in args::strs(x, "ids").into_iter().filter(|i| ids.contains(i)) {
                let pos = placed(st, &who).0;
                let way = if x["path"].is_array() {
                    let line = args::v3s(x, "path", 2)?;
                    let mut sum = vec![0f32];
                    line.windows(2).for_each(|w| sum.push(sum[sum.len() - 1] + dist(w[0], w[1])));
                    let own = pos.iter().map(|p| near(&line, &sum, *p)).collect();
                    Way::Path { line, sum, tip: args::f(x, "tip", 0.01).max(1e-5), own }
                } else {
                    let axis = norm_or(args::v3(x, "axis", Y)?, Y);
                    let (lo, hi) = pos.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(dot(*p, axis)), h.max(dot(*p, axis))));
                    Way::Side { axis, lo, hi }
                };
                out.push(Draw { who, rows: Rows::read(x), way });
            }
        }
        Ok(Draws(out))
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.0.iter().map(|d| &d.who)
    }

    pub fn shape(&self, st: &Stage, t: f32, out: &mut Shapes) {
        for d in &self.0 {
            let k = d.rows.one("k", t).unwrap_or(1.0).clamp(0.0, 1.0);
            if k >= 1.0 {
                continue;
            }
            let (pos, _) = out.entry(d.who.clone()).or_insert_with(|| placed(st, &d.who));
            match &d.way {
                Way::Path { line, sum, tip, own } => {
                    let head = k * (sum[sum.len() - 1] + tip);
                    let end = spot(line, sum, head.min(sum[sum.len() - 1]));
                    for (p, (s, off)) in pos.iter_mut().zip(own) {
                        let u = ((head - s) / tip).clamp(0.0, 1.0);
                        let wide = engine_core_base::fm::sqrtf(u * (2.0 - u));
                        *p = if *s >= head { end } else { add(spot(line, sum, *s), mul(*off, if k <= 0.0 { 0.0 } else { wide })) };
                    }
                }
                Way::Side { axis, lo, hi } => {
                    let level = lo + (hi - lo) * k;
                    pos.iter_mut().for_each(|p| *p = madd(*p, *axis, (level - dot(*p, *axis)).min(0.0)));
                }
            }
        }
    }
}
