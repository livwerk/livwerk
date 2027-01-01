use crate::audit::{Issue, cm};
use crate::feel::{find, moved, xf};
use crate::solid::Put;
use crate::space::World;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;

#[derive(Clone, Debug)]
pub struct Zone {
    pub who: String,
    pub what: String,
    pub up: bool,
    pub x: Xf,
    pub size: V3,
}

pub fn read(v: &Value) -> Zone {
    let c = |v: &Value| [0, 1, 2].map(|k| v[k].as_f64().unwrap_or(0.0) as f32);
    Zone { who: v["who"].as_str().unwrap_or_default().into(), what: v["what"].as_str().unwrap_or_default().into(), up: v["up"] == true, x: Xf { x: c(&v["m"][0]), y: c(&v["m"][1]), z: c(&v["m"][2]), t: c(&v["t"]) }, size: c(&v["size"]) }
}

fn clip(poly: &mut Vec<V3>, k: usize, at: f32, side: f32) {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (p, q) = ((a[k] - at) * side, (b[k] - at) * side);
        if p >= 0.0 {
            out.push(a);
        }
        if (p >= 0.0) != (q >= 0.0) {
            out.push(lerp(a, b, p / (p - q)));
        }
    }
    *poly = out;
}

impl Zone {
    fn span(&self) -> (V3, V3) {
        ([-self.size[0] * 0.5 + 0.015, 0.06, 0.012], [self.size[0] * 0.5 - 0.015, self.size[1], self.size[2] - 0.004])
    }

    fn free(&self, p: &Put) -> Option<(f32, V3)> {
        let (lo, hi) = self.span();
        let back = self.x.inverse()?.mul(p.x);
        let k = if self.up { 1 } else { 2 };
        let mid = self.x.point(mul(add(lo, hi), 0.5));
        let (a, b) = (0..8).map(|i| self.x.point([0, 1, 2].map(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] }))).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), q| (vmin(a, q), vmax(b, q)));
        if (0..3).any(|k| p.lo[k] > b[k] || p.hi[k] < a[k]) {
            return None;
        }
        let mut best: Option<(f32, V3)> = p.within(mid).then_some((0.0, mid));
        for t in &p.s.tris {
            let q = t.map(|v| back.point(v));
            if (0..3).any(|k| q.iter().all(|v| v[k] < lo[k]) || q.iter().all(|v| v[k] > hi[k])) {
                continue;
            }
            let mut l = q.to_vec();
            for k in 0..3 {
                clip(&mut l, k, lo[k], 1.0);
                clip(&mut l, k, hi[k], -1.0);
            }
            for v in l {
                let d = if v[k] <= lo[k] + 1e-4 { 0.0 } else { v[k] };
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, self.x.point(v)));
                }
            }
        }
        best
    }
}

pub fn issues(w: &World, zones: &[Zone]) -> Vec<Issue> {
    let mut out: Vec<Issue> = Vec::new();
    let mut worst: Option<(String, f32)> = None;
    for z in zones {
        let own = |n: &str| n.strip_prefix(z.who.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('.'));
        let (lo, hi) = (sub(z.x.t, [len(z.size); 3]), add(z.x.t, [len(z.size); 3]));
        let mut best: Option<(f32, V3, u32)> = None;
        w.near(lo, hi, |i| {
            if !own(w.name(i as usize))
                && let Some((d, at)) = z.free(&w.nodes[i as usize].put)
                && best.is_none_or(|b| d < b.0)
            {
                best = Some((d, at, i));
            }
        });
        let Some((d, at, i)) = best else { continue };
        let by = w.name(i as usize).to_string();
        let miss = z.size[if z.up { 1 } else { 2 }] - d;
        let text = if z.up {
            if worst.as_ref().is_some_and(|x| x.0 == z.who && x.1 >= miss) {
                continue;
            }
            out.retain(|x| !(x.kind == "Blocked" && x.who[0] == z.who && x.text.contains("headroom")));
            worst = Some((z.who.clone(), miss));
            format!("{} {}: headroom only {}, blocked by {by}, short by {}", z.who, z.what, cm(d), cm(miss))
        } else {
            format!("{} {} requires depth {}, blocked by {by}, only {} available, short by {}", z.who, z.what, cm(z.size[2]), cm(d), cm(miss))
        };
        out.push(Issue { kind: "Blocked", who: vec![z.who.clone()], by: Some(by), text, at, reach: len(z.size) * 0.7, weight: 70.0, deep: miss, fix: None, hot: [Vec::new(), vec![i]] });
    }
    out
}

pub fn ask(a: &Value) -> Result<Value, ApiError> {
    let on = a["on"].as_array().into_iter().flatten().map(|o| Ok(moved(&*find(o)?, &xf(&o["frame"])))).collect::<Result<Vec<_>, ApiError>>()?;
    let zones: Vec<Zone> = a["zones"].as_array().into_iter().flatten().map(read).collect();
    let got = crate::par::rows(zones.len() as u32, &|i| {
        let z = &zones[i as usize];
        on.iter().enumerate().flat_map(|(k, l)| l.iter().filter_map(move |p| z.free(p).map(|f| (f.0, k)))).min_by(|a, b| a.0.total_cmp(&b.0))
    });
    Ok(json!(got.into_iter().map(|g| g.map(|(d, k)| json!([d, k]))).collect::<Vec<_>>()))
}
