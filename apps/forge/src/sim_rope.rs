use crate::args;
use crate::motion::GONE;
use crate::sim::{DT, Ride, World, num};
use crate::sim_soft::Soft;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_sim::cord::{Look, Skin};
use engine_core_sim::rope::{Cord, End, Rope, lay};
use engine_core_sim::wall::Place;

pub struct Line {
    pub of: Soft,
    pub rope: Rope,
    pub skin: Skin,
    pub joints: Vec<usize>,
    pub taut: f32,
}

pub fn line(a: &Value, lead: &mut dyn FnMut(&str) -> Option<u32>) -> Result<Line, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let (from, free) = (num(&a["from"], "at"), !a["to"].is_object());
    let radius = args::f(a, "radius", 0.005).clamp(2e-4, 1.0);
    let to = if free { None } else { Some(num(&a["to"], "at")) };
    let long = args::f(a, "length", to.map_or(0.5, |b| dist(from, b)));
    if !(long > radius) {
        return Err(ApiError::bad_args(format!("{id} length must be larger than its radius")));
    }
    let chain = args::f(a, "link", 0.0);
    let links = if chain > 0.0 { (long / chain).round().clamp(2.0, 600.0) as usize } else { ((long / (radius * 4.0)).ceil() as usize).clamp(16, 90) };
    let mut cuts: Vec<(f32, usize)> = a["cuts"].as_array().into_iter().flatten().map(|c| (args::f(c, "at", 0.0), ((args::f(c, "where", 0.5) * links as f32) as usize).clamp(1, links - 2))).collect();
    cuts.sort_by_key(|c| c.1);
    cuts.dedup_by_key(|c| c.1);
    let joints: Vec<usize> = cuts.iter().map(|c| c.1).collect();
    let of = Cord { length: long, radius: if chain > 0.0 { chain * 0.36 } else { radius }, links, stiff: args::f(a, "stiff", 0.1).clamp(0.0, 1.0), damp: args::f(a, "damp", 0.4).max(0.0), grip: args::f(a, "grip", 0.5).max(0.0) };
    let end = to.unwrap_or([from[0], from[1] - long, from[2]]);
    let mut tie = |v: &Value, at: V3| lead(v["by"].as_str().unwrap_or("")).map(|lead| End { lead, at });
    let ends = [tie(&a["from"], from), to.and_then(|p| tie(&a["to"], p))];
    let mut rope = Rope::new(lay(from, end, long, links), ends, of, cuts);
    rope.relax(from, to, &[], &[], None);
    let look = Look { radius, twist: args::f(a, "twist", 0.0), link: (chain > 0.0).then_some([long / links as f32, args::f(a, "wire", chain * 0.14)]) };
    let skin = Skin::new(rope.x.len(), rope.rest, &joints, look);
    Ok(Line { of: Soft::new(&id, Vec::new(), 0, &Value::Null), rope, skin, joints, taut: 0.0 })
}

impl Line {
    pub fn shape(&mut self) -> Vec<V3> {
        let f = self.rope.frames(&self.joints);
        self.skin.pose(&f).0
    }
}

impl World<'_> {
    pub fn tug(&mut self, bodies: &mut [engine_core_sim::body::Body], whose: &[Option<usize>], next: &[Xf]) {
        if bodies.is_empty() {
            return;
        }
        let ends: Vec<[Option<(Option<usize>, V3, Xf)>; 2]> = self.ropes.iter().map(|l| l.rope.ends.map(|e| { let e = e?; let r = &self.leads[e.lead as usize]; Some((self.body_of(r, whose), e.at, self.pose(r, next))) })).collect();
        for _ in 0..24 {
            let mut most = 0f32;
            for (l, e) in self.ropes.iter_mut().zip(&ends) {
                let who = e.map(|e| e.and_then(|e| e.0));
                if who == [None, None] {
                    continue;
                }
                let spot = e.map(|e| e.map(|(k, at, x)| k.map_or(x, |k| bodies[k].pose).point(at)));
                let f = l.rope.pull(who, spot, bodies, DT);
                l.of.worst[2] = l.of.worst[2].max(f);
                most = most.max(f);
            }
            if most <= 1e-6 {
                break;
            }
        }
    }

    fn body_of(&self, r: &Ride, whose: &[Option<usize>]) -> Option<usize> {
        self.rides.iter().position(|x| match (x, r) { (Ride::Lump(a), Ride::Lump(b)) => a == b, _ => false }).and_then(|i| whose[i])
    }

    pub fn swing(&mut self, t: f32, at: &[Place], leads: &[Place]) {
        for l in &mut self.ropes {
            l.rope.snip(t);
            let tied = l.rope.ends.map(|e| e.map(|e| { let p = &leads[e.lead as usize]; (p.now.point(e.at), p.next.point(e.at)) }));
            let tied = tied.map(|e| e.filter(|_| true));
            if tied.iter().flatten().any(|p| !p.1[0].is_finite()) {
                continue;
            }
            l.rope.step(DT, tied, &self.walls, at, self.air.ground, self.air.wind);
            if let ([Some(a), Some(b)], 1) = (tied, l.rope.parts.len()) {
                l.taut = l.taut.max(dist(a.1, b.1) / l.rope.of.length);
            }
        }
    }

    pub fn warm(&mut self, now: &[Xf]) {
        let at: Vec<Place> = self.rides.iter().map(|r| { let x = self.pose(r, now); Place::new(x, x) }).collect();
        let leads: Vec<Xf> = self.leads.iter().map(|r| self.pose(r, now)).collect();
        for l in &mut self.ropes {
            let e = l.rope.ends.map(|e| e.map(|e| leads[e.lead as usize]).filter(|x| *x != GONE).zip(e).map(|(x, e)| x.point(e.at)));
            if let Some(a) = e[0] {
                l.rope.relax(a, e[1], &self.walls, &at, self.air.ground);
            }
        }
    }
}

pub fn register(reg: &mut Registry) {
    reg.command("sim.rope", "绳子或链条的网格:两头挂住、按自重垂下来(rope、chain 用的)", |ctx, a| {
        let mut l = line(a, &mut |_| None)?;
        let f = l.rope.frames(&l.joints);
        let m = l.skin.mesh(&f, args::s(a, "mat", "default"));
        let nodes = l.rope.x.len();
        let mut out = crate::cmd_mesh::add(ctx, a, m)?;
        out["nodes"] = json!(nodes);
        Ok(out)
    }).open().inner();
}
