use crate::args;
use crate::pour::{AWAY, Pour, Wet};
use crate::sim::{DT, World, num};
use engine_api::{Value, json};
use engine_core_mesh::noise::Rng;
use engine_core_mesh::v::*;
use engine_core_sim::body::Body;
use engine_core_sim::liquid::{Brew, Kick, Liquid};
use engine_core_sim::liquid_feel::Guests;
use engine_core_sim::jet::Jet;
use engine_core_sim::spout::{Crown, Spout};
use engine_core_sim::wall::Place;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub struct Tank {
    pub id: String,
    pub liquid: Liquid,
    spouts: Vec<Spout>,
    crowns: Vec<Crown>,
    born: Vec<f32>,
    pub frames: Vec<Vec<V3>>,
    pub landed: Option<f32>,
    pub fills: Vec<(Vec<String>, f32)>,
    pub fine: f32,
    pub auto: bool,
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
    let spouts = list("spouts").iter().enumerate().map(|(i, s)| {
        let radius = args::f(s, "radius", 0.006).max(1e-4);
        let ooze = of.viscosity / (of.density * of.tension.max(1e-4) * radius).sqrt();
        let grow = 0.27 * (of.tension / (of.density * radius * radius * radius)).sqrt() / (1.0 + 3.0 * ooze);
        let path = s["path"].as_array().into_iter().flatten().map(|p| { let v = |k: usize| p[k].as_f64().unwrap_or(0.0) as f32; [[v(0), v(1), v(2)], [v(3), v(4), v(5)]] }).collect();
        let jet = Jet { path, fps: args::f(s, "fps", 60.0), from: args::f(s, "from", 0.0), to: args::f(s, "to", f32::MAX), radius, speed: args::f(s, "speed", 0.5).max(0.02), rough: args::f(s, "rough", 0.3), grow, seed: (seed % 97) as f32 * 1.7 + i as f32 * 5.3 };
        Spout { jet, rng: Rng::new(seed * 97 + i as u64), owed: 0.0, own: i as u32, laid: 0 }
    }).filter(|s| !s.jet.path.is_empty()).collect();
    let crowns = list("bursts").iter().enumerate().map(|(i, d)| Crown::new(args::f(d, "at", 0.0), num(d, "p"), norm_or(num(d, "n"), Y), args::f(d, "volume", 1e-5), args::f(d, "speed", 2.0), args::f(d, "spread", 0.5), of.grain, seed * 131 + i as u64)).collect();
    let fills = list("fills").iter().map(|f| (args::strs(f, "ids"), args::f(f, "fill", 0.8))).collect();
    Tank { id: args::s(a, "id", "pour").into(), liquid: Liquid::new(of), spouts, crowns, born: Vec::new(), frames: Vec::new(), landed: None, fills, fine: args::f(a, "fine", 1.0).clamp(0.1, 6.0), auto: b["grain"].is_null() }
}

pub fn damp(a: &Value, many: usize) -> Damp {
    let hand = a["amount"].as_f64().filter(|_| a["hand"] == true).map(|x| (x as f32, args::f(a, "at", 0.0), args::f(a, "until", args::f(a, "at", 0.0))));
    Damp { wet: Wet { marks: vec![[f32::MAX, 0.0, 0.0]; many], soak: args::f(a, "soak", 0.25), dry: args::f(a, "dry", 0.0), hand }, amount: args::f(a, "amount", 1.0).clamp(0.0, 1.0) }
}

impl Tank {
    pub fn grain(&mut self, d: f32) {
        self.liquid = Liquid::new(Brew { grain: d, ..self.liquid.of });
    }

    pub fn keep(&mut self) {
        let mut all = vec![AWAY; self.liquid.made as usize];
        self.liquid.id.iter().zip(&self.liquid.x).for_each(|(i, p)| all[*i as usize] = *p);
        self.frames.push(all);
    }

    pub fn finish(mut self, fps: f32) -> (String, Arc<Pour>) {
        let d = self.liquid.of.grain;
        self.born.resize(self.liquid.made as usize, 0.0);
        let mut layers = vec![u32::MAX; self.liquid.made as usize];
        layers.copy_from_slice(self.liquid.layers());
        let jets = self.spouts.into_iter().map(|s| s.jet).collect();
        let mut p = Pour { fps, grain: d, cell: d * 0.55, born: self.born, hit: self.liquid.hit.clone(), layers, jets, frames: self.frames, slots: 0 };
        p.measure();
        (self.id, Arc::new(p))
    }

    pub fn tell(&self) -> Value {
        let each = (self.liquid.of.grain as f64).powi(3) * 1000.0;
        let r = |x: f64| (x * 1e5).round() / 1e5;
        json!({"kind": "liquid", "grains": self.liquid.made, "grain": r(self.liquid.of.grain as f64), "left": self.liquid.x.len(), "liters": r(self.liquid.made as f64 * each), "cost": self.liquid.cost.map(|x| r(x)), "links": self.liquid.links, "landed": self.landed, "speed": r(self.liquid.v.iter().map(|v| len(*v)).fold(0.0, f32::max) as f64)})
    }
}

impl World<'_> {
    pub fn flow(&mut self, t: f32, at: &[Place], whose: &[Option<usize>], bodies: &mut [Body], first: &[Xf]) {
        let mut kicks: Vec<Kick> = Vec::new();
        for k in &mut self.tanks {
            for s in &mut k.spouts {
                s.run(&mut k.liquid, t, DT);
            }
            for c in &mut k.crowns {
                c.run(&mut k.liquid, t, DT);
            }
            k.born.resize(k.liquid.made as usize, t);
            let spins = k.liquid.step(DT, &self.walls, at, self.air.ground, &mut Guests { whose, bodies });
            for (b, x) in bodies.iter_mut().zip(first) {
                b.pose = *x;
                b.v[1] += if spins { 9.81 * DT } else { 0.0 };
            }
            kicks.append(&mut k.liquid.kicks);
            if k.landed.is_none() && (!k.liquid.marks.is_empty() || self.air.ground.is_some_and(|g| k.liquid.x.iter().any(|p| p[1] < g + k.liquid.of.grain))) {
                k.landed = Some(t + DT);
            }
            if self.damps.is_empty() {
                continue;
            }
            let grain = k.liquid.of.grain;
            let mut drunk = BTreeSet::new();
            for m in &k.liquid.marks {
                let owns = &self.owners[m.wall as usize];
                let i = owns.partition_point(|o| o.0 <= m.tri).saturating_sub(1);
                let Some((from, id)) = owns.get(i) else { continue };
                let Some(d) = self.damps.get_mut(id) else { continue };
                let mesh = &self.cast.st.objs[id].mesh;
                let v = mesh.tri((m.tri - from) as usize % mesh.nt().max(1));
                let p = self.walls[m.wall as usize].tri(m.tri as usize);
                let q = m.at;
                if self.walls[m.wall as usize].limp {
                    let full = v.iter().map(|i| d.wet.marks[*i][2]).sum::<f32>() / 3.0;
                    let odd = engine_core_mesh::noise::hash3(m.who as i32, (t * 120.0) as i32, 1, 9) as f32 / u32::MAX as f32;
                    if full < 0.97 && odd < 0.3 * (1.0 - full) + 0.02 && drunk.insert(m.who) {
                        let area = len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) * 0.5;
                        let more = grain * grain * grain / 0.0005 / area.max(1e-9) * 0.5;
                        v.iter().for_each(|i| { let e = &mut d.wet.marks[*i]; *e = [e[0].min(t), t, (e[2] + more).min(1.6)]; });
                    }
                    continue;
                }
                for (i, c) in v.iter().zip(p) {
                    let near = 1.0 - dist(q, c) / (grain * 3.5);
                    if near > 0.0 {
                        let e = &mut d.wet.marks[*i];
                        *e = [e[0].min(t), t, (e[2] + near * 0.07).min(d.amount)];
                    }
                }
            }
            k.liquid.drop(&drunk);
        }
        self.yield_to(&kicks);
    }

    fn yield_to(&mut self, kicks: &[Kick]) {
        for k in kicks {
            let w = &self.walls[k.wall as usize];
            let (tri, share) = (k.tri as usize, w.shares(k.at, k.tri as usize));
            if let Some(s) = self.sheets.iter_mut().find(|s| s.of.wall == Some(k.wall) && s.of.live) {
                let v = self.cast.st.objs[&s.of.id].mesh.tri(tri);
                s.cloth.nudge([0, 1, 2].map(|i| (s.of.class[v[i]], share[i])), k.push);
            } else if let Some(b) = self.blobs.iter_mut().find(|b| b.of.wall == Some(k.wall) && b.of.live) {
                let v = self.cast.st.objs[&b.of.id].mesh.tri(tri);
                b.jelly.nudge([0, 1, 2].map(|i| (b.of.class[v[i]], share[i])), k.push);
            }
        }
        self.sheets.iter_mut().for_each(|s| s.cloth.yield_now());
        self.blobs.iter_mut().for_each(|b| b.jelly.yield_now());
    }

    pub fn soak(&mut self, t: f32) {
        for s in &mut self.sheets {
            if let Some(d) = self.damps.get_mut(&s.of.id) {
                let l = &mut d.wet.marks;
                for _ in 0..3 {
                    for (a, b, _) in &s.cloth.pull {
                        let (a, b) = (s.nodes[*a as usize] as usize, s.nodes[*b as usize] as usize);
                        let more = (l[a][2] - l[b][2]) * 0.12;
                        if more.abs() > 0.004 {
                            let (from, to) = if more > 0.0 { (a, b) } else { (b, a) };
                            l[from][2] -= more.abs();
                            l[to][2] += more.abs();
                            l[to][0] = l[to][0].min(t);
                            l[to][1] = l[to][1].max(l[from][1]);
                        }
                    }
                }
                for (i, c) in s.of.class.iter().enumerate() {
                    l[i] = l[s.nodes[*c as usize] as usize];
                }
                let l = d.wet.at(t);
                let much = l.iter().sum::<f32>() / l.len().max(1) as f32;
                s.cloth.soak(&s.dry, much);
            }
        }
    }

    pub fn dried(&mut self) -> BTreeMap<String, Arc<Wet>> {
        std::mem::take(&mut self.damps).into_iter().map(|(k, d)| (k, Arc::new(d.wet))).collect()
    }
}
