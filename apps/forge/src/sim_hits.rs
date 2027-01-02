use crate::motion::GONE;
use crate::reel_cast::Cast;
use crate::sim::{Lump, Ride, v3, vc, xf_of};
use engine_api::{Value, json};
use engine_core_mesh::v::*;
use rapier3d::prelude::*;
use std::collections::{BTreeMap, HashMap};

const APART: f32 = 0.08;
const MOST: usize = 600;

#[derive(Default)]
pub struct Hits {
    pub still: Vec<usize>,
    pub who: HashMap<ColliderHandle, Ride>,
    pub ground: Option<ColliderHandle>,
    last: BTreeMap<(String, String), f32>,
    was: HashMap<RigidBodyHandle, (V3, V3, V3)>,
    pub out: Vec<Value>,
}

pub fn place(r: &Ride, lumps: &[Lump], bits: &[(String, V3, RigidBodyHandle)], w: &PhysicsWorld) -> Xf {
    let at = match r {
        Ride::Lump(k) if lumps[*k].broke.is_none() => Some((lumps[*k].body, lumps[*k].centre)),
        Ride::Shard(n) => bits.iter().find(|b| b.0 == *n).map(|b| (b.2, b.1)),
        _ => None,
    };
    at.map_or(GONE, |(h, c)| xf_of(&(*w.bodies[h].position() * Pose::from_translation(vc(mul(c, -1.0))))))
}

impl Hits {
    pub fn name(&self, r: &Ride, cast: &Cast, lumps: &[Lump], at: V3) -> String {
        match r {
            Ride::Track(i) | Ride::Flesh(i) => cast.ids[*i].clone(),
            Ride::Lump(k) => lumps[*k].ids[0].clone(),
            Ride::Shard(n) => n.clone(),
            Ride::Still => {
                let gap = |i: usize| { let (l, h) = cast.st.objs[&cast.ids[i]].bounds(); (0..3).map(|a| (l[a] - at[a]).max(at[a] - h[a]).max(0.0).powi(2)).sum::<f32>() };
                let near = self.still.iter().copied().min_by(|a, b| gap(*a).total_cmp(&gap(*b)));
                near.map_or("ground".into(), |i| cast.ids[i].clone())
            }
        }
    }

    pub fn touch(&mut self, t: f32, a: &str, b: &str, at: V3, n: V3, v: V3, push: f32) {
        let key = if a < b { (a.to_string(), b.to_string()) } else { (b.to_string(), a.to_string()) };
        let old = self.last.insert(key, t);
        if old.is_some_and(|x| t - x < APART) || self.out.len() >= MOST {
            return;
        }
        let r = |x: f32| (x as f64 * 1e4).round() / 1e4;
        let l = |p: V3| p.map(r);
        self.out.push(json!({"t": r(t), "a": a, "b": b, "at": l(at), "n": l(n), "v": l(v), "speed": r(dot(v, n).abs()), "push": r(push)}));
    }

    pub fn before(&mut self, w: &PhysicsWorld, lumps: &[Lump], bits: &[(String, V3, RigidBodyHandle)]) {
        self.was.clear();
        for h in lumps.iter().filter(|l| l.live && l.broke.is_none()).map(|l| l.body).chain(bits.iter().map(|b| b.2)) {
            let b = &w.bodies[h];
            self.was.insert(h, (v3(b.linvel()), v3(b.angvel()), v3(b.center_of_mass())));
        }
    }

    pub fn rests(&self, h: RigidBodyHandle, v: V3) -> bool {
        self.was.get(&h).is_none_or(|w| v[1] - w.0[1] > -4.9 * crate::sim::DT)
    }

    pub fn after(&mut self, t: f32, w: &PhysicsWorld, cast: &Cast, lumps: &[Lump]) {
        let mut found = Vec::new();
        for p in w.contact_pairs().filter(|p| p.has_any_active_contact()) {
            let push = p.total_impulse_magnitude();
            if push <= 0.0 {
                continue;
            }
            let Some((m, s)) = p.solver_manifolds().iter().find_map(|m| Some((m, m.data.solver_contacts.first()?))) else { continue };
            let (q1, q2) = m.data.solver_contact_world_points(s, &w.bodies);
            let (at, n) = (v3((q1 + q2) * 0.5), v3(m.data.normal));
            let speed = |h: Option<RigidBodyHandle>| h.and_then(|h| self.was.get(&h)).map_or([0.0; 3], |(v, s, c)| add(*v, cross(*s, sub(at, *c))));
            let name = |c: ColliderHandle| if Some(c) == self.ground { "ground".into() } else { self.who.get(&c).map_or(String::new(), |r| self.name(r, cast, lumps, at)) };
            found.push((name(p.collider1), name(p.collider2), at, n, sub(speed(m.data.rigid_body1), speed(m.data.rigid_body2)), push));
        }
        found.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        found.into_iter().filter(|f| !f.0.is_empty() && !f.1.is_empty()).for_each(|(a, b, at, n, v, push)| self.touch(t, &a, &b, at, n, v, push));
    }
}
