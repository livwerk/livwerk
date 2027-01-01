use crate::args;
use crate::motion::{GONE, Keys, Motion};
use crate::reel_cast::Cast;
use crate::sim_hits::Hits;
use crate::sim_rope::Line;
use crate::sim_soft::Soft;
use crate::stage::Obj;
use engine_api::{Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use engine_core_sim::body::Body;
use engine_core_sim::cloth::{Air, Cloth};
use engine_core_sim::jelly::Jelly;
use engine_core_sim::wall::{Place, Wall};
use rapier3d::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const DT: f32 = 1.0 / 120.0;
const EVERY: usize = 2;

pub fn vc(p: V3) -> Vector {
    Vector::new(p[0], p[1], p[2])
}

pub fn v3(p: Vector) -> V3 {
    [p.x, p.y, p.z]
}

pub fn xf_of(p: &Pose) -> Xf {
    let r = |v: V3| v3(p.rotation * vc(v));
    Xf { x: r(X), y: r(Y), z: r(Z), t: v3(p.translation) }
}

fn pose_of(x: &Xf) -> Pose {
    let (a, b) = (norm_or(x.x, X), norm_or(x.y, Y));
    let c = norm_or(cross(a, b), Z);
    let b = cross(c, a);
    Pose::from_parts(vc(x.t), Rotation::from_mat3(&Matrix::from_cols(vc(a), vc(b), vc(c))))
}

pub struct Lump {
    pub ids: Vec<String>,
    pub centre: V3,
    pub body: RigidBodyHandle,
    pub at: f32,
    pub push: V3,
    pub turn: V3,
    pub bounce: f32,
    pub grip: f32,
    pub heavy: f32,
    pub tough: f32,
    pub shards: Vec<(String, V3)>,
    pub live: bool,
    pub broke: Option<f32>,
    pub was: V3,
}

pub struct Blob {
    pub of: Soft,
    pub jelly: Jelly,
}

pub struct Sheet {
    pub of: Soft,
    pub cloth: Cloth,
}

#[derive(Clone)]
pub enum Ride {
    Still,
    Track(usize),
    Lump(usize),
    Shard(String),
}

pub struct Done {
    pub motions: BTreeMap<String, Arc<Motion>>,
    pub shards: Vec<(String, Obj)>,
    pub breaks: Vec<(String, f32)>,
    pub calm: bool,
    pub lost: Vec<String>,
    pub told: Value,
}

pub fn num(a: &Value, k: &str) -> V3 {
    args::v3(a, k, [0.0; 3]).unwrap_or([0.0; 3])
}

pub struct World<'a> {
    pub w: PhysicsWorld,
    pub cast: Cast<'a>,
    pub lumps: Vec<Lump>,
    pub blobs: Vec<Blob>,
    pub sheets: Vec<Sheet>,
    pub ropes: Vec<Line>,
    pub walls: Vec<Wall>,
    pub rides: Vec<Ride>,
    pub leads: Vec<Ride>,
    pub movers: Vec<(usize, RigidBodyHandle, bool)>,
    pub pieces: BTreeMap<String, (Mesh, V3)>,
    pub bits: Vec<(String, V3, RigidBodyHandle)>,
    pub air: Air,
    pub floor_grip: f32,
    pub hits: Hits,
}

impl World<'_> {
    fn handle(&self, r: &Ride) -> Option<(RigidBodyHandle, V3)> {
        match r {
            Ride::Lump(k) => Some((self.lumps[*k].body, self.lumps[*k].centre)).filter(|_| self.lumps[*k].broke.is_none()),
            Ride::Shard(n) => self.bits.iter().find(|b| b.0 == *n).map(|b| (b.2, b.1)),
            _ => None,
        }
    }

    fn whole(&self, h: RigidBodyHandle, centre: V3) -> Xf {
        xf_of(&(*self.w.bodies[h].position() * Pose::from_translation(vc(mul(centre, -1.0)))))
    }

    pub fn pose(&self, r: &Ride, at: &[Xf]) -> Xf {
        match r {
            Ride::Still => Xf::ID,
            Ride::Track(i) => at[*i],
            r => self.handle(r).map_or(GONE, |(h, c)| self.whole(h, c)),
        }
    }

    fn drive(&mut self, t: f32, at: &[Xf]) {
        for (i, b, on) in &mut self.movers {
            let there = at[*i].det() > 0.3;
            if there != *on {
                self.w.bodies[*b].set_enabled(there);
                *on = there;
            }
            if there {
                self.w.bodies[*b].set_next_kinematic_position(pose_of(&at[*i]));
            }
        }
        for l in self.lumps.iter_mut().filter(|l| !l.live && l.broke.is_none()) {
            let lead = self.cast.ids.iter().position(|x| *x == l.ids[0]).unwrap_or(0);
            let b = &mut self.w.bodies[l.body];
            if t >= l.at {
                let (v, s) = (b.linvel(), b.angvel());
                b.set_body_type(RigidBodyType::Dynamic, true);
                b.set_linvel(v + vc(l.push), true);
                b.set_angvel(s + vc(l.turn), true);
                l.live = true;
                l.was = v3(v + vc(l.push));
            } else {
                b.set_next_kinematic_position(pose_of(&at[lead]) * Pose::from_translation(vc(l.centre)));
            }
        }
    }

    fn burst(&mut self, t: f32) {
        for l in &mut self.lumps {
            if !l.live || l.shards.is_empty() || l.broke.is_some() {
                continue;
            }
            let b = &self.w.bodies[l.body];
            let v = v3(b.linvel());
            let jolt = dist(v, madd(l.was, Y, -9.81 * DT));
            l.was = v;
            if jolt < l.tough * 1.3 || t <= l.at + DT * 2.0 {
                continue;
            }
            let (p, spin) = (*b.position(), v3(b.angvel()));
            self.w.remove_body(l.body);
            l.broke = Some(t);
            let back = p * Pose::from_translation(vc(mul(l.centre, -1.0)));
            for (name, c) in &l.shards {
                let (m, _) = &self.pieces[name];
                let here = back * Pose::from_translation(vc(*c));
                let arm = v3(here.translation - p.translation);
                let out = mul(norm_or([arm[0], arm[1].abs() * 0.4, arm[2]], Y), jolt * 0.16);
                let speed = add(add(v, cross(spin, arm)), out);
                let shape = crate::sim_make::body_shape(crate::sim_make::hulls(std::slice::from_ref(m), *c), l.bounce * 0.6, l.grip, l.heavy);
                let h = self.w.insert(RigidBodyBuilder::dynamic().pose(here).linvel(vc(speed)).angvel(vc(mul(spin, 1.0))).ccd_enabled(true).angular_damping(0.4), shape).0;
                self.bits.push((name.clone(), *c, h));
            }
        }
    }

    fn bodies(&self) -> (Vec<Body>, Vec<RigidBodyHandle>, Vec<Option<usize>>) {
        let (mut l, mut who) = (Vec::new(), Vec::new());
        let whose = self.rides.iter().map(|r| {
            let (h, c) = self.handle(r)?;
            let b = self.w.bodies.get(h).filter(|b| b.is_dynamic())?;
            let m = b.mass_properties();
            let i = &m.effective_world_inv_inertia;
            let (v, w) = (v3(b.linvel()), v3(b.angvel()));
            let pose = self.whole(h, c);
            l.push(Body { pose, was: pose, mid: add(c, v3(b.local_center_of_mass())), v, w, start: (v, w), light: m.local_mprops.inv_mass, turn: [[i.m11, i.m12, i.m13], [i.m12, i.m22, i.m23], [i.m13, i.m23, i.m33]] });
            who.push(h);
            Some(l.len() - 1)
        }).collect();
        (l, who, whose)
    }

    fn wobble(&mut self, t: f32, now: &[Xf], next: &[Xf]) {
        if self.blobs.is_empty() && self.ropes.is_empty() {
            return;
        }
        let (mut bodies, who, whose) = self.bodies();
        let first: Vec<Xf> = bodies.iter().map(|b| b.pose).collect();
        let at: Vec<Place> = if self.blobs.is_empty() { Vec::new() } else { self.rides.iter().zip(&whose).map(|(r, k)| match k {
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
        bodies.iter_mut().for_each(|b| b.drift(DT));
        self.tug(&mut bodies, &whose, next);
        for (b, h) in bodies.iter().zip(who) {
            let (v, w) = b.change(DT);
            if len(v) > 1e-7 || len(w) > 1e-7 {
                let r = &mut self.w.bodies[h];
                r.set_linvel(r.linvel() + vc(v), true);
                r.set_angvel(r.angvel() + vc(w), true);
            }
        }
        if !self.sheets.is_empty() {
            for b in &self.blobs {
                if let Some(k) = b.of.wall {
                    let (x, m) = (b.jelly.shape(), &self.cast.st.objs[&b.of.id].mesh);
                    self.walls[k as usize].reshape((0..m.nt()).map(|t| m.tri(t).map(|i| x[b.of.class[i] as usize])));
                }
            }
        }
    }

    fn drape(&mut self, t: f32, before: &[Xf], tied: &[Xf], now: &[Xf], next: &[Xf]) {
        if self.sheets.is_empty() && self.ropes.is_empty() {
            return;
        }
        let at: Vec<Place> = self.rides.iter().zip(before).map(|(r, a)| Place::new(*a, self.pose(r, next))).collect();
        let leads: Vec<Place> = self.leads.iter().zip(tied).map(|(r, a)| Place::new(*a, self.pose(r, next))).collect();
        self.swing(t, &at, &leads);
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
            if s.cloth.step(t, DT, (a, z), walls, &at, u32::MAX, &leads, air) {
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
            let most = (len(v3(b.linvel())) * 0.5 + 0.05) / len(v).max(1e-9);
            let k = most.min(1.0);
            b.apply_impulse(vc(mul(j, k)), true);
            let turn = sub(l, cross(v3(b.center_of_mass()), j));
            b.apply_torque_impulse(vc(mul(turn, k)), true);
        }
    }

    pub fn run(mut self, secs: f32) -> Done {
        let fps = 1.0 / (DT * EVERY as f32);
        let frames = (secs * fps).ceil() as usize + 1;
        let mut keys: BTreeMap<String, Vec<Xf>> = BTreeMap::new();
        let mut soft: BTreeMap<String, Vec<Vec<V3>>> = BTreeMap::new();
        let mut now = self.cast.at(0.0);
        self.warm(&now);
        for f in 0..frames {
            for l in &self.lumps {
                let x = if l.broke.is_some() { GONE } else { self.whole(l.body, l.centre) };
                keys.entry(l.ids[0].clone()).or_default().push(x);
            }
            for (name, c, h) in &self.bits {
                keys.entry(name.clone()).or_insert_with(|| vec![GONE; f]).push(self.whole(*h, *c));
            }
            for b in &self.blobs {
                let x = b.jelly.shape();
                soft.entry(b.of.id.clone()).or_default().push(b.of.class.iter().map(|k| x[*k as usize]).collect());
            }
            for l in &mut self.ropes {
                soft.entry(l.of.id.clone()).or_default().push(l.shape());
            }
            for s in &mut self.sheets {
                soft.entry(s.of.id.clone()).or_default().push(s.of.class.iter().map(|k| s.cloth.x[*k as usize]).collect());
                if s.of.live && f % 6 == 0 {
                    let at: Vec<Place> = self.rides.iter().map(|r| { let x = match r { Ride::Still => Xf::ID, Ride::Track(i) => now[*i], r => crate::sim_hits::place(r, &self.lumps, &self.bits, &self.w) }; Place::new(x, x) }).collect();
                    s.of.worst[1] = s.of.worst[1].max(engine_core_sim::cloth_feel::deepest(&s.cloth, &self.walls, &at, u32::MAX));
                }
            }
            if f + 1 == frames {
                break;
            }
            for k in 0..EVERY {
                let t = (f * EVERY + k) as f32 * DT;
                let next = self.cast.at(t + DT);
                let before: Vec<Xf> = if self.sheets.is_empty() && self.ropes.is_empty() { Vec::new() } else { self.rides.iter().map(|r| self.pose(r, &now)).collect() };
                let tied: Vec<Xf> = self.leads.iter().map(|r| self.pose(r, &now)).collect();
                self.drive(t + DT, &next);
                self.wobble(t, &now, &next);
                self.hits.before(&self.w, &self.lumps, &self.bits);
                self.w.step();
                self.hits.after(t + DT, &self.w, &self.cast, &self.lumps);
                self.burst(t + DT);
                self.drape(t, &before, &tied, &now, &next);
                now = next;
            }
        }
        self.finish(fps, keys, soft)
    }

    fn finish(mut self, fps: f32, mut keys: BTreeMap<String, Vec<Xf>>, soft: BTreeMap<String, Vec<Vec<V3>>>) -> Done {
        let slow = |h: RigidBodyHandle| { let b = &self.w.bodies[h]; len(v3(b.linvel())) < 0.06 };
        let calm = self.lumps.iter().filter(|l| l.live && l.broke.is_none()).all(|l| slow(l.body)) && self.bits.iter().all(|b| slow(b.2));
        let lost = keys.iter().filter(|(_, l)| l.last().is_some_and(|x| *x != GONE && (!x.t[1].is_finite() || x.t[1] < -40.0))).map(|(k, _)| k.clone()).chain(soft.iter().filter(|(_, l)| l.last().is_some_and(|x| x.iter().any(|p| !p[1].is_finite() || p[1] < -40.0))).map(|(k, _)| k.clone())).collect();
        let mut motions: BTreeMap<String, Arc<Motion>> = BTreeMap::new();
        for l in &self.lumps {
            let m = Arc::new(Motion { fps, keys: Keys::Rigid(keys.remove(&l.ids[0]).unwrap_or_default()) });
            l.ids.iter().for_each(|i| drop(motions.insert(i.clone(), m.clone())));
        }
        let shards = self.bits.iter().filter_map(|(n, _, _)| Some((n.clone(), Obj::new(self.pieces.remove(n)?.0)))).collect();
        motions.extend(keys.into_iter().map(|(k, l)| (k, Arc::new(Motion { fps, keys: Keys::Rigid(l) }))));
        motions.extend(soft.into_iter().map(|(k, l)| (k, Arc::new(Motion { fps, keys: Keys::Soft(l) }))));
        let r = |x: f32| (x as f64 * 1e4).round() / 1e4;
        let time = |x: Option<f32>| x.map(r);
        let mut told = serde_json::Map::new();
        for b in &self.blobs {
            let [cells, nodes, feelers] = b.jelly.count();
            told.insert(b.of.id.clone(), json!({"kind": "jelly", "landed": time(b.of.landed), "still": time(b.of.calm), "volume": [r(b.of.worst[0]), r(b.of.worst[1])], "cells": cells, "nodes": nodes, "feelers": feelers}));
        }
        for l in &self.ropes {
            told.insert(l.of.id.clone(), json!({"kind": "rope", "length": r(l.rope.of.length), "stretch": r(l.rope.worst), "taut": r(l.taut), "pull": r(l.of.worst[2]), "pieces": l.rope.parts.len()}));
        }
        for s in &self.sheets {
            told.insert(s.of.id.clone(), json!({"kind": "cloth", "landed": time(s.of.landed), "still": time(s.of.calm), "stretch": r(s.of.worst[0]), "deep": r(s.of.worst[1]), "crossings": engine_core_sim::cloth_feel::crossings(&s.cloth)}));
        }
        Done { motions, shards, breaks: self.lumps.iter().filter_map(|l| Some((l.ids[0].clone(), l.broke?))).collect(), calm, lost, told: json!({"soft": told, "hits": self.hits.out}) }
    }
}
