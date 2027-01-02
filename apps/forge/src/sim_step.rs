use crate::sim::{DT, Ride, Sheet, World, v3, vc};
use engine_core_mesh::v::*;
use engine_core_sim::body::Body;
use engine_core_sim::wall::Place;
use rapier3d::prelude::*;
use std::collections::BTreeMap;

impl World<'_> {
    fn bodies(&self) -> (Vec<Body>, Vec<RigidBodyHandle>, Vec<Option<usize>>) {
        let (mut l, mut who) = (Vec::new(), Vec::new());
        let whose = self.rides.iter().map(|r| {
            let (h, c) = self.handle(r)?;
            let b = self.w.bodies.get(h).filter(|b| b.is_dynamic())?;
            let m = b.mass_properties();
            let i = &m.effective_world_inv_inertia;
            let (v, w) = (v3(b.linvel()), v3(b.angvel()));
            let pose = self.whole(h, c);
            l.push(Body { pose, was: pose, mid: add(c, v3(b.local_center_of_mass())), v, w, start: (v, w), light: m.local_mprops.inv_mass, held: false, load: ([0.0; 3], [0.0; 3]), turn: [[i.m11, i.m12, i.m13], [i.m12, i.m22, i.m23], [i.m13, i.m23, i.m33]] });
            who.push(h);
            Some(l.len() - 1)
        }).collect();
        (l, who, whose)
    }

    pub fn wobble(&mut self, t: f32, now: &[Xf], next: &[Xf]) {
        if self.blobs.is_empty() && self.ropes.is_empty() && self.tanks.is_empty() {
            return;
        }
        let (mut bodies, who, whose) = self.bodies();
        let first: Vec<Xf> = bodies.iter().map(|b| b.pose).collect();
        let at: Vec<Place> = if self.blobs.is_empty() && self.tanks.is_empty() { Vec::new() } else { self.rides.iter().zip(&whose).map(|(r, k)| match k {
            Some(k) => {
                let mut b = bodies[*k].clone();
                b.drift(DT);
                Place::new(b.was, b.pose)
            }
            None => match r {
                Ride::Lump(k) if self.lumps[*k].broke.is_none() => { let i = self.cast.ids.iter().position(|x| *x == self.lumps[*k].ids[0]).unwrap_or(0); Place::new(now[i], next[i]) }
                r => Place::new(self.pose(r, now), self.pose(r, next)),
            },
        }).collect() };
        let floor = self.air.ground.map(|g| (g, self.floor_grip));
        for b in &mut self.blobs {
            let (a, z) = (&now[b.of.lead], &next[b.of.lead]);
            if t < b.of.at {
                b.jelly.carry(a, z, DT);
            } else {
                if !b.of.live {
                    b.jelly.shove(b.of.push, b.of.turn);
                    b.of.live = true;
                }
                if t >= b.of.until {
                    b.jelly.free();
                    b.of.until = f32::MAX;
                }
                let l = b.jelly.step(DT, 4, (a, z), &self.walls, &at, b.of.wall.unwrap_or(u32::MAX), &whose, &mut bodies, floor);
                for (b, x) in bodies.iter_mut().zip(&first) {
                    b.pose = *x;
                    b.v[1] += 9.81 * DT;
                }
                if !l.is_empty() {
                    b.of.landed.get_or_insert(t);
                }
                for h in l {
                    let other = self.rides.get(h.wall as usize).map_or("ground".into(), |r| self.hits.name(r, &self.cast, &self.lumps, h.at));
                    let v = whose.get(h.wall as usize).copied().flatten().map_or([0.0; 3], |k| bodies[k].start.0);
                    self.hits.touch(t, &b.of.id, &other, h.at, h.n, sub(b.jelly.pace(), v), h.push);
                }
            }
            let quiet = b.jelly.v.iter().map(|v| len(*v)).fold(0.0, f32::max) < 0.05;
            b.of.calm = if quiet && b.of.live { b.of.calm.or(Some(t)) } else { None };
            let v = b.jelly.volume();
            b.of.worst = [b.of.worst[0].min(v), b.of.worst[1].max(v), 0.0];
        }
        if !self.tanks.is_empty() {
            for (b, h) in bodies.iter_mut().zip(&who) {
                b.held = self.hits.rests(*h, b.start.0);
            }
            self.flow(t, &at, &whose, &mut bodies, &first);
            bodies.iter_mut().for_each(|b| b.held = false);
        }
        bodies.iter_mut().for_each(|b| b.drift(DT));
        self.tug(&mut bodies, &whose, next);
        for (b, h) in bodies.iter().zip(who) {
            let (v, w) = b.change(DT);
            let r = &mut self.w.bodies[h];
            r.reset_forces(false);
            r.reset_torques(false);
            r.add_force(vc(mul(b.load.0, 1.0 / DT)), true);
            r.add_torque(vc(mul(b.load.1, 1.0 / DT)), true);
            if len(v) > 1e-7 || len(w) > 1e-7 {
                r.set_linvel(r.linvel() + vc(v), true);
                r.set_angvel(r.angvel() + vc(w), true);
            }
        }
        if self.blobs.iter().any(|b| b.of.wall.is_some()) {
            let spans: Vec<(V3, V3)> = self.blobs.iter().map(|b| b.jelly.bounds()).collect();
            let all = !self.sheets.is_empty() || !self.ropes.is_empty() || !self.tanks.is_empty();
            for (i, b) in self.blobs.iter().enumerate() {
                if let Some(k) = b.of.wall {
                    let near = |o: &(V3, V3)| (0..3).all(|a| o.0[a] < spans[i].1[a] + 0.1 && o.1[a] > spans[i].0[a] - 0.1);
                    if !all && !spans.iter().enumerate().any(|(j, o)| j != i && near(o)) {
                        self.walls[k as usize].park();
                        continue;
                    }
                    let (x, m) = (b.jelly.shape(), &self.cast.st.objs[&b.of.id].mesh);
                    self.walls[k as usize].reshape((0..m.nt()).map(|t| m.tri(t).map(|i| x[b.of.class[i] as usize])));
                }
            }
        }
    }

    pub fn drape(&mut self, t: f32, before: &[Xf], tied: &[Xf], now: &[Xf], next: &[Xf]) {
        if self.sheets.is_empty() && self.ropes.is_empty() {
            return;
        }
        let at: Vec<Place> = self.rides.iter().zip(before).map(|(r, a)| Place::new(*a, self.pose(r, next))).collect();
        let leads: Vec<Place> = self.leads.iter().zip(tied).map(|(r, a)| Place::new(*a, self.pose(r, next))).collect();
        self.swing(t, &at, &leads);
        let was: Vec<Vec<V3>> = if self.sheets.len() > 1 { self.sheets.iter().map(|s| s.cloth.x.clone()).collect() } else { Vec::new() };
        let (walls, air, many) = (&self.walls, &self.air, self.sheets.len() > 1);
        let one = |s: &mut Sheet| {
            let (a, z) = (&now[s.of.lead], &next[s.of.lead]);
            if t < s.of.at {
                s.cloth.carry(a, z, DT);
                return;
            }
            if !s.of.live {
                s.cloth.v.iter_mut().for_each(|v| *v = add(*v, s.of.push));
                s.of.live = true;
            }
            if s.cloth.step(t, DT, (a, z), walls, &at, s.of.wall.unwrap_or(u32::MAX), &leads, air) {
                s.of.landed.get_or_insert(t);
            }
            s.of.calm = if s.cloth.speed() < 0.05 { s.of.calm.or(Some(t)) } else { None };
            s.of.worst[0] = s.of.worst[0].max(s.cloth.stretch);
        };
        #[cfg(not(target_arch = "wasm32"))]
        if many {
            std::thread::scope(|k| self.sheets.iter_mut().for_each(|s| drop(k.spawn(|| one(s)))));
        } else {
            self.sheets.iter_mut().for_each(one);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = many;
            self.sheets.iter_mut().for_each(one);
        }
        let span = |s: &Sheet| s.cloth.x.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        let near = |p: &(V3, V3), q: &(V3, V3), gap: f32| (0..3).all(|c| p.0[c] < q.1[c] + gap && p.1[c] > q.0[c] - gap);
        for i in 0..self.sheets.len() {
            let (head, tail) = self.sheets.split_at_mut(i + 1);
            let a = &mut head[i];
            for (k, b) in tail.iter_mut().enumerate() {
                if a.of.live && b.of.live && near(&span(a), &span(b), 0.03) {
                    engine_core_sim::cloth_feel::meet(&mut a.cloth, &mut b.cloth, (&was[i], &was[i + 1 + k]));
                }
            }
        }
        let wet = self.tanks.iter().flat_map(|k| &k.liquid.x).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        for s in &self.sheets {
            if let Some(k) = s.of.wall {
                if !near(&span(s), &wet, 0.1) {
                    self.walls[k as usize].park();
                    continue;
                }
                let m = &self.cast.st.objs[&s.of.id].mesh;
                self.walls[k as usize].reshape((0..m.nt()).map(|t| m.tri(t).map(|i| s.cloth.x[s.of.class[i] as usize])));
            }
        }
        self.recoil();
    }

    fn recoil(&mut self) {
        let mut all: BTreeMap<(u32, u32), (RigidBodyHandle, V3, V3)> = BTreeMap::new();
        for s in self.sheets.iter().filter(|s| s.of.live) {
            for (r, (j, l)) in self.rides.iter().zip(&s.cloth.back).filter(|x| x.1.0 != [0.0; 3]) {
                if let Some((h, _)) = self.handle(r).filter(|h| self.w.bodies[h.0].is_dynamic()) {
                    let e = all.entry(h.into_raw_parts()).or_insert((h, [0.0; 3], [0.0; 3]));
                    (e.1, e.2) = (add(e.1, *j), add(e.2, *l));
                }
            }
        }
        for (h, j, l) in all.into_values() {
            let b = &mut self.w.bodies[h];
            let v = mul(j, 1.0 / b.mass().max(1e-6));
            let into = -dot(v3(b.linvel()), norm_or(v, Y));
            let most = (into.max(0.0) + 9.81 * DT * 1.5) / len(v).max(1e-9);
            let k = most.min(1.0);
            b.apply_impulse(vc(mul(j, k)), true);
            let turn = sub(l, cross(v3(b.center_of_mass()), j));
            b.apply_torque_impulse(vc(mul(turn, k)), true);
        }
    }

    pub fn flesh(&mut self, t: f32) {
        if !self.rides.iter().any(|r| matches!(r, Ride::Flesh(_))) {
            return;
        }
        let Ok(mut all) = self.cast.shapes(t) else { return };
        for (r, w) in self.rides.iter().zip(&mut self.walls) {
            if let Ride::Flesh(i) = r
                && let Some((p, _)) = all.remove(&self.cast.ids[*i])
            {
                let m = &self.cast.st.objs[&self.cast.ids[*i]].mesh;
                w.reshape((0..m.nt()).map(|k| m.tri(k).map(|v| p[v])));
            }
        }
    }
}
