use crate::args;
use crate::motion::{GONE, Keys, Motion};
use crate::reel_cast::Cast;
use crate::pour::{Pour, Wet};
use crate::sim_flow::{Damp, Tank};
use crate::sim_hits::Hits;
use crate::sim_rope::Line;
use crate::sim_soft::Soft;
use crate::sim_watch::Guard;
use crate::stage::Obj;
use engine_api::{Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use engine_core_sim::cloth::{Air, Cloth, Fabric};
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
    pub dry: Fabric,
    pub nodes: Vec<u32>,
}

#[derive(Clone)]
pub enum Ride {
    Still,
    Track(usize),
    Lump(usize),
    Shard(String),
    Flesh(usize),
}

pub struct Done {
    pub motions: BTreeMap<String, Arc<Motion>>,
    pub shards: Vec<(String, Obj)>,
    pub breaks: Vec<(String, f32)>,
    pub calm: bool,
    pub lost: Vec<String>,
    pub told: Value,
    pub pours: Vec<(String, Arc<Pour>)>,
    pub wets: BTreeMap<String, Arc<Wet>>,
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
    pub tanks: Vec<Tank>,
    pub damps: BTreeMap<String, Damp>,
    pub owners: Vec<Vec<(u32, String)>>,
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
    pub fn handle(&self, r: &Ride) -> Option<(RigidBodyHandle, V3)> {
        match r {
            Ride::Lump(k) => Some((self.lumps[*k].body, self.lumps[*k].centre)).filter(|_| self.lumps[*k].broke.is_none()),
            Ride::Shard(n) => self.bits.iter().find(|b| b.0 == *n).map(|b| (b.2, b.1)),
            _ => None,
        }
    }

    pub fn whole(&self, h: RigidBodyHandle, centre: V3) -> Xf {
        xf_of(&(*self.w.bodies[h].position() * Pose::from_translation(vc(mul(centre, -1.0)))))
    }

    pub fn pose(&self, r: &Ride, at: &[Xf]) -> Xf {
        match r {
            Ride::Still => Xf::ID,
            Ride::Track(i) | Ride::Flesh(i) => at[*i],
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

    pub fn run(mut self, secs: f32) -> Done {
        let fps = 1.0 / (DT * EVERY as f32);
        let frames = (secs * fps).ceil() as usize + 1;
        let mut keys: BTreeMap<String, Vec<Xf>> = BTreeMap::new();
        let mut soft: BTreeMap<String, Vec<Vec<V3>>> = BTreeMap::new();
        let mut now = self.cast.at(0.0);
        self.warm(&now);
        self.brim(&now);
        let mut guard = Guard::default();
        let mut cost = [0f64; 5];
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
            self.tanks.iter_mut().for_each(Tank::keep);
            for l in &mut self.ropes {
                soft.entry(l.of.id.clone()).or_default().push(l.shape());
            }
            for s in &mut self.sheets {
                soft.entry(s.of.id.clone()).or_default().push(s.of.class.iter().map(|k| s.cloth.x[*k as usize]).collect());
                if s.of.live && f % 6 == 0 {
                    let at: Vec<Place> = self.rides.iter().map(|r| { let x = match r { Ride::Still => Xf::ID, Ride::Track(i) | Ride::Flesh(i) => now[*i], r => crate::sim_hits::place(r, &self.lumps, &self.bits, &self.w) }; Place::new(x, x) }).collect();
                    s.of.worst[1] = s.of.worst[1].max(engine_core_sim::cloth_feel::deepest(&s.cloth, &self.walls, &at, u32::MAX));
                }
            }
            let t = f as f32 / fps;
            let centres: BTreeMap<&String, V3> = self.lumps.iter().map(|l| (&l.ids[0], l.centre)).chain(self.bits.iter().map(|b| (&b.0, b.1))).collect();
            keys.iter().filter_map(|(n, l)| Some((n, l.last()?))).filter(|x| *x.1 != GONE).for_each(|(n, x)| guard.rigid(t, n, &Xf::translate(x.point(centres.get(n).copied().unwrap_or([0.0; 3])))));
            soft.iter().filter_map(|(n, l)| Some((n, l.last()?))).for_each(|(n, x)| guard.soft(t, n, x));
            if f + 1 == frames || guard.broken() {
                break;
            }
            if f % 6 == 0 && !self.damps.is_empty() {
                self.soak(t);
            }
            for k in 0..EVERY {
                let t = (f * EVERY + k) as f32 * DT;
                let mut clock = std::time::Instant::now();
                let mut lap = |k: usize| { cost[k] += clock.elapsed().as_secs_f64(); clock = std::time::Instant::now(); };
                let next = self.cast.at(t + DT);
                self.flesh(t + DT);
                let before: Vec<Xf> = if self.sheets.is_empty() && self.ropes.is_empty() { Vec::new() } else { self.rides.iter().map(|r| self.pose(r, &now)).collect() };
                let tied: Vec<Xf> = self.leads.iter().map(|r| self.pose(r, &now)).collect();
                lap(0);
                self.drive(t + DT, &next);
                self.wobble(t, &now, &next);
                lap(1);
                self.hits.before(&self.w, &self.lumps, &self.bits);
                self.w.step();
                self.hits.after(t + DT, &self.w, &self.cast, &self.lumps);
                self.burst(t + DT);
                lap(2);
                self.drape(t, &before, &tied, &now, &next);
                lap(3);
                lap(4);
                now = next;
            }
        }
        self.finish(fps, keys, soft, guard, cost)
    }

    fn finish(mut self, fps: f32, mut keys: BTreeMap<String, Vec<Xf>>, soft: BTreeMap<String, Vec<Vec<V3>>>, guard: Guard, cost: [f64; 5]) -> Done {
        let slow = |h: RigidBodyHandle| { let b = &self.w.bodies[h]; len(v3(b.linvel())) < 0.06 };
        let calm = self.lumps.iter().filter(|l| l.live && l.broke.is_none()).all(|l| slow(l.body)) && self.bits.iter().all(|b| slow(b.2));
        let lost = keys.iter().filter(|(_, l)| l.last().is_some_and(|x| *x != GONE && (!x.t[1].is_finite() || x.t[1] < -40.0))).map(|(k, _)| k.clone()).chain(soft.iter().filter(|(_, l)| l.last().is_some_and(|x| x.iter().any(|p| !p[1].is_finite() || p[1] < -40.0))).map(|(k, _)| k.clone())).collect();
        let mut motions: BTreeMap<String, Arc<Motion>> = BTreeMap::new();
        for l in &self.lumps {
            let m = Arc::new(Motion { fps, keys: Keys::Rigid(keys.remove(&l.ids[0]).unwrap_or_default()) });
            l.ids.iter().for_each(|i| drop(motions.insert(i.clone(), m.clone())));
        }
        let moved = json!(self.lumps.iter().flat_map(|l| &l.ids).chain(soft.keys()).collect::<Vec<_>>());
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
        for k in &self.tanks {
            told.insert(k.id.clone(), k.tell());
        }
        let wets = self.dried();
        let pours = std::mem::take(&mut self.tanks).into_iter().map(|k| k.finish(fps)).collect();
        for l in &self.ropes {
            told.insert(l.of.id.clone(), json!({"kind": "rope", "length": r(l.rope.of.length), "stretch": r(l.rope.worst), "taut": r(l.taut), "pull": r(l.of.worst[2]), "pieces": l.rope.parts.len()}));
        }
        for s in &self.sheets {
            told.insert(s.of.id.clone(), json!({"kind": "cloth", "landed": time(s.of.landed), "still": time(s.of.calm), "stretch": r(s.of.worst[0]), "deep": r(s.of.worst[1]), "crossings": engine_core_sim::cloth_feel::crossings(&s.cloth)}));
        }
        Done { motions, shards, breaks: self.lumps.iter().filter_map(|l| Some((l.ids[0].clone(), l.broke?))).collect(), calm, lost, told: json!({"moved": moved, "cost": cost.map(|x| (x * 100.0).round() / 100.0), "soft": told, "hits": self.hits.out, "fault": guard.faults.first().map(|f| f.say())}), pours, wets }
    }
}
