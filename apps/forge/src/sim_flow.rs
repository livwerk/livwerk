use crate::args;
use crate::pour::{AWAY, Pour, Wet};
use crate::sim::{DT, World, num};
use engine_api::{Value, json};
use engine_core_mesh::noise::Rng;
use engine_core_mesh::v::*;
use engine_core_sim::liquid::{Brew, Liquid};
use engine_core_sim::spout::{Spout, burst};
use engine_core_sim::wall::Place;
use std::collections::BTreeMap;
use std::sync::Arc;

struct Drop {
    at: f32,
    p: V3,
    n: V3,
    volume: f32,
    speed: f32,
    spread: f32,
}

pub struct Tank {
    pub id: String,
    pub liquid: Liquid,
    spouts: Vec<Spout>,
    drops: Vec<Drop>,
    rng: Rng,
    born: Vec<f32>,
    pub frames: Vec<Vec<V3>>,
    pub landed: Option<f32>,
}

pub struct Damp {
    pub wet: Wet,
    amount: f32,
}

pub fn tank(a: &Value) -> Tank {
    let b = &a["brew"];
    let of = Brew { grain: args::f(b, "grain", 0.004).clamp(0.0008, 0.1), density: args::f(b, "density", 1000.0).max(1.0), viscosity: args::f(b, "viscosity", 0.001).max(0.0), tension: args::f(b, "tension", 0.072).max(0.0), cling: args::f(b, "cling", 1.0).clamp(0.0, 4.0) };
    let seed = args::u(a, "seed", 1) as u64;
    let list = |k: &str| a[k].as_array().cloned().unwrap_or_default();
    let spouts = list("spouts").iter().enumerate().map(|(i, s)| Spout {
        path: s["path"].as_array().into_iter().flatten().map(|p| { let v = |k: usize| p[k].as_f64().unwrap_or(0.0) as f32; [[v(0), v(1), v(2)], [v(3), v(4), v(5)]] }).collect(),
        fps: args::f(s, "fps", 60.0),
        from: args::f(s, "from", 0.0),
        to: args::f(s, "to", f32::MAX),
        radius: args::f(s, "radius", 0.006),
        speed: args::f(s, "speed", 0.5).max(0.02),
        rough: args::f(s, "rough", 0.3),
        rng: Rng::new(seed * 97 + i as u64),
        owed: 0.0,
    }).filter(|s| !s.path.is_empty()).collect();
    let drops = list("bursts").iter().map(|d| Drop { at: args::f(d, "at", 0.0), p: num(d, "p"), n: norm_or(num(d, "n"), Y), volume: args::f(d, "volume", 1e-5), speed: args::f(d, "speed", 2.0), spread: args::f(d, "spread", 0.5) }).collect();
    Tank { id: args::s(a, "id", "pour").into(), liquid: Liquid::new(of), spouts, drops, rng: Rng::new(seed), born: Vec::new(), frames: Vec::new(), landed: None }
}

pub fn damp(a: &Value, many: usize) -> Damp {
    let hand = a["amount"].as_f64().filter(|_| a["hand"] == true).map(|x| (x as f32, args::f(a, "at", 0.0), args::f(a, "until", args::f(a, "at", 0.0))));
    Damp { wet: Wet { marks: vec![[f32::MAX, 0.0, 0.0]; many], soak: args::f(a, "soak", 0.25), dry: args::f(a, "dry", 0.0), hand }, amount: args::f(a, "amount", 1.0).clamp(0.0, 1.0) }
}

impl Tank {
    pub fn keep(&mut self) {
        let mut all = vec![AWAY; self.liquid.made as usize];
        self.liquid.id.iter().zip(&self.liquid.x).for_each(|(i, p)| all[*i as usize] = *p);
        self.frames.push(all);
    }

    pub fn finish(mut self, fps: f32) -> (String, Arc<Pour>) {
        let d = self.liquid.of.grain;
        self.born.resize(self.liquid.made as usize, 0.0);
        let mut p = Pour { fps, grain: d, cell: d * 0.55, born: self.born, frames: self.frames, slots: 0 };
        p.measure();
        (self.id, Arc::new(p))
    }

    pub fn tell(&self) -> Value {
        let each = (self.liquid.of.grain as f64).powi(3) * 1000.0;
        let r = |x: f64| (x * 1e5).round() / 1e5;
        json!({"kind": "liquid", "grains": self.liquid.made, "left": self.liquid.x.len(), "liters": r(self.liquid.made as f64 * each), "cost": self.liquid.cost.map(|x| r(x)), "links": self.liquid.links, "landed": self.landed, "speed": r(self.liquid.v.iter().map(|v| len(*v)).fold(0.0, f32::max) as f64)})
    }
}

impl World<'_> {
    pub fn flow(&mut self, t: f32, before: &[Xf], next: &[Xf]) {
        if self.tanks.is_empty() {
            return;
        }
        let at: Vec<Place> = self.rides.iter().zip(before).map(|(r, a)| Place::new(*a, self.pose(r, next))).collect();
        for k in &mut self.tanks {
            for s in &mut k.spouts {
                s.run(&mut k.liquid, t, DT);
            }
            for d in k.drops.iter().filter(|d| d.at >= t && d.at < t + DT) {
                burst(&mut k.liquid, d.p, d.n, d.volume, d.speed, d.spread, &mut k.rng);
            }
            k.born.resize(k.liquid.made as usize, t);
            k.liquid.step(DT, &self.walls, &at, self.air.ground);
            if k.landed.is_none() && (!k.liquid.marks.is_empty() || self.air.ground.is_some_and(|g| k.liquid.x.iter().any(|p| p[1] < g + k.liquid.of.grain))) {
                k.landed = Some(t + DT);
            }
            if self.damps.is_empty() {
                continue;
            }
            let grain = k.liquid.of.grain;
            for m in &k.liquid.marks {
                let owns = &self.owners[m.wall as usize];
                let i = owns.partition_point(|o| o.0 <= m.tri).saturating_sub(1);
                let Some((from, id)) = owns.get(i) else { continue };
                let Some(d) = self.damps.get_mut(id) else { continue };
                let mesh = &self.cast.st.objs[id].mesh;
                let v = mesh.tri((m.tri - from) as usize % mesh.nt().max(1));
                let p = self.walls[m.wall as usize].tri(m.tri as usize);
                let q = at[m.wall as usize].back[1].point(m.at);
                for (i, c) in v.iter().zip(p) {
                    let near = 1.0 - dist(q, c) / (grain * 3.5);
                    if near > 0.0 {
                        let e = &mut d.wet.marks[*i];
                        *e = [e[0].min(t), t, (e[2] + near * 0.25).min(d.amount)];
                    }
                }
            }
        }
    }

    pub fn dried(&mut self) -> BTreeMap<String, Arc<Wet>> {
        std::mem::take(&mut self.damps).into_iter().map(|(k, d)| (k, Arc::new(d.wet))).collect()
    }
}
