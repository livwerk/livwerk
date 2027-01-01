use crate::args;
use crate::motion::{GONE, Keys, Motion};
use crate::reel_cast::Cast;
use crate::sim_cloth::{Sheet, Wall};
use crate::sim_soft::held;
use crate::stage::{Obj, Stage};
use engine_api::{ApiError, Value};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use rapier3d::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const DT: f32 = 1.0 / 120.0;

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

struct Lump {
    ids: Vec<String>,
    centre: V3,
    body: RigidBodyHandle,
    at: f32,
    push: V3,
    turn: V3,
    bounce: f32,
    grip: f32,
    heavy: f32,
    tough: f32,
    shards: Vec<(String, V3)>,
    live: bool,
    broke: Option<f32>,
    was: V3,
}

struct Blob {
    id: String,
    class: Vec<u32>,
    body: SoftBodyHandle,
    pins: Vec<(usize, V3)>,
}

enum Ride {
    Still,
    Track(usize),
    Key(String),
}

pub struct Done {
    pub motions: BTreeMap<String, Arc<Motion>>,
    pub shards: Vec<(String, Obj)>,
    pub breaks: Vec<(String, f32)>,
    pub calm: bool,
    pub lost: Vec<String>,
    pub told: Value,
}

fn hulls(m: &[Mesh], centre: V3) -> Vec<(Pose, SharedShape)> {
    let mut out = Vec::new();
    for m in m {
        for s in crate::solid::solids(m, &[]).iter().flatten() {
            let (tris, closed) = (&s.tris, s.closed);
            let flat: Vec<V3> = tris.iter().flatten().map(|p| sub(*p, centre)).collect();
            let w = topo::weld(&flat, 1e-6);
            let mut pos: Vec<V3> = w.rep.iter().map(|r| flat[*r as usize]).collect();
            let Some(hull) = SharedShape::convex_hull(&pos.iter().map(|p| vc(*p)).collect::<Vec<_>>()) else { continue };
            let own: f32 = tris.iter().map(|t| dot(sub(t[0], centre), cross(sub(t[1], centre), sub(t[2], centre))) / 6.0).sum::<f32>().abs();
            let full = hull.mass_properties(1.0).mass();
            if closed && own > 0.0 && full > own * 1.25 && tris.len() > 12 {
                let mut idx: Vec<[u32; 3]> = (0..tris.len() as u32).map(|t| [0, 1, 2].map(|k| w.class[(t * 3 + k) as usize])).collect();
                if idx.len() > 1600 {
                    crate::decim::decimate(&mut pos, &mut idx, 1600, f32::MAX, &|_| false);
                }
                let pts: Vec<Vector> = pos.iter().map(|p| vc(*p)).collect();
                let c = ColliderBuilder::convex_decomposition(&pts, &idx).build();
                out.push((Pose::identity(), c.shared_shape().clone()));
            } else {
                out.push((Pose::identity(), hull));
            }
        }
    }
    out
}

fn body_shape(l: Vec<(Pose, SharedShape)>, bounce: f32, grip: f32, heavy: f32) -> ColliderBuilder {
    let flat: Vec<(Pose, SharedShape)> = l.into_iter().flat_map(|(p, s)| match s.as_compound() {
        Some(c) => c.shapes().to_vec(),
        None => vec![(p, s)],
    }).collect();
    ColliderBuilder::compound(flat).restitution(bounce).friction(grip).density(400.0 * heavy)
}

pub fn num(a: &Value, k: &str) -> V3 {
    args::v3(a, k, [0.0; 3]).unwrap_or([0.0; 3])
}

pub struct World<'a> {
    w: PhysicsWorld,
    cast: Cast<'a>,
    lumps: Vec<Lump>,
    blobs: Vec<Blob>,
    sheets: Vec<Sheet>,
    walls: Vec<(Vec<[V3; 3]>, f32, Ride)>,
    floor: Option<f32>,
    movers: Vec<(usize, RigidBodyHandle, bool)>,
    pieces: BTreeMap<String, (Mesh, V3)>,
    bits: Vec<(String, V3, RigidBodyHandle)>,
    wind: V3,
    gust: f32,
}

impl<'a> World<'a> {
    pub fn new(st: &'a Stage, a: &Value) -> Result<World<'a>, ApiError> {
        let cast = Cast::new(st, a)?;
        let mut w = PhysicsWorld::new();
        w.integration_parameters.set_dt(DT);
        w.integration_parameters.num_solver_iterations = 6;
        let mut taken: Vec<String> = args::strs(a, "skip");
        let (mut lumps, mut pieces) = (Vec::new(), BTreeMap::new());
        let mut size = Vec::new();
        for b in a["bodies"].as_array().into_iter().flatten() {
            let ids: Vec<String> = args::strs(b, "ids").into_iter().filter(|i| st.objs.contains_key(i)).collect();
            if ids.is_empty() {
                continue;
            }
            let meshes: Vec<Mesh> = ids.iter().map(|i| st.objs[i].whole()).collect();
            let (lo, hi) = meshes.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), m| { let (a, b) = m.bounds(); (vmin(l, a), vmax(h, b)) });
            let centre = mul(add(lo, hi), 0.5);
            size.push(dist(lo, hi));
            let (bounce, grip, heavy) = (args::f(b, "bounce", 0.25).clamp(0.0, 0.98), args::f(b, "grip", 0.6).max(0.0), args::f(b, "heavy", 1.0).max(0.01));
            let n = args::u(b, "pieces", 0) as usize;
            let mut shards = Vec::new();
            if n > 1 {
                for (id, m) in ids.iter().zip(&meshes) {
                    if !engine_core_mesh::check::check(m, 1e-5).closed() {
                        if ids.len() > 1 { continue }
                        return Err(ApiError::bad_args(format!("{id} is not a closed solid and cannot break")).hint("Close openings first, or thicken thin shells with mesh.solidify"));
                    }
                    let mat = args::s(b, "inner", m.mats.first().map_or("default", |s| s.as_str())).to_string();
                    let tile = st.tiles.get(&mat).map_or(1.0, |t| t[0].abs().max(1e-3));
                    let focus = b["focus"].is_array().then(|| num(b, "focus"));
                    let each = if ids.len() > 1 { (n as f32 * dist(m.bounds().0, m.bounds().1) / dist(lo, hi)).ceil().max(2.0) as usize } else { n };
                    for (k, s) in crate::frac::shatter(m, each, focus, args::u(b, "seed", 1), &mat, tile).into_iter().enumerate() {
                        let (l, h) = s.bounds();
                        let name = format!("{id}.shard.{k}");
                        let c = mul(add(l, h), 0.5);
                        shards.push((name.clone(), c));
                        pieces.insert(name, (s, c));
                    }
                }
            }
            let at = args::f(b, "at", 0.0).max(0.0);
            let body = w.insert(RigidBodyBuilder::kinematic_position_based().translation(vc(centre)).ccd_enabled(true).can_sleep(true), body_shape(hulls(&meshes, centre), bounce, grip, heavy)).0;
            taken.extend(ids.iter().cloned());
            lumps.push(Lump { ids, centre, body, at, push: num(b, "push"), turn: num(b, "turn"), bounce, grip, heavy, tough: args::f(b, "tough", 1.0), shards, live: false, broke: None, was: [0.0; 3] });
        }
        let (mut sheets, mut blobs, mut walls) = (Vec::new(), Vec::new(), Vec::new());
        let with_cloth = a["cloths"].as_array().into_iter().flatten().any(|c| c["jelly"] != true);
        let soup = |m: &Mesh| (0..m.nt()).map(|t| m.tri_pos(t)).collect::<Vec<[V3; 3]>>();
        if with_cloth {
            for l in &lumps {
                let l: &Lump = l;
                walls.push((l.ids.iter().flat_map(|i| soup(&st.objs[i].whole())).collect(), l.grip, Ride::Key(l.ids[0].clone())));
            }
            for (n, (m, _)) in &pieces {
                walls.push((soup(m), 0.6, Ride::Key(n.clone())));
            }
        }
        for c in a["cloths"].as_array().into_iter().flatten() {
            let id = args::s(c, "id", "").to_string();
            let m = st.obj(&id)?.whole();
            if c["jelly"] != true {
                if m.nt() == 0 {
                    return Err(ApiError::bad_args(format!("{id} is empty")));
                }
                taken.push(id.clone());
                sheets.push(Sheet::new(&id, &m, c));
                continue;
            }
            let weld = topo::weld(&m.pos, 1e-6);
            let pos: Vec<V3> = weld.rep.iter().map(|r| m.pos[*r as usize]).collect();
            let tris: Vec<[u32; 3]> = m.idx.chunks_exact(3).map(|t| [0, 1, 2].map(|k| weld.class[t[k] as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
            let stiff = args::f(c, "stiff", 0.3).clamp(0.0, 1.0);
            let pins = held(&pos, &c["hold"]);
            let area: f32 = tris.iter().map(|t| len(cross(sub(pos[t[1] as usize], pos[t[0] as usize]), sub(pos[t[2] as usize], pos[t[0] as usize]))) * 0.5).sum();
            let edge = engine_core_base::fm::sqrtf(area / tris.len().max(1) as f32 * 2.3);
            let soft = SoftBodyBuilder::trimesh(pos.iter().map(|p| vc(*p)).collect(), tris.clone()).ok_or_else(|| ApiError::bad_args(format!("{id} is empty")))?;
            let mut mat = SoftBodyMaterial::default();
            mat.edge_softness = SpringCoefficients::new(4.0 + 20.0 * stiff, 1.0);
            mat.bend_softness = SpringCoefficients::new(3.0 + 12.0 * stiff, 0.7);
            mat.shape_matching_softness = SpringCoefficients::new(1.5 + 10.0 * stiff, 0.35);
            mat.volume_softness = SpringCoefficients::new(12.0, 0.8);
            let heavy = args::f(c, "heavy", 1.0).max(0.01);
            let thick = args::f(c, "thick", 0.004).max(edge * 0.12).min(edge * 0.5);
            let soft = soft.material(mat).shape_matching(true).volume_preservation(true).particle_radius(thick)
                .mass((m.volume().abs() as f32 * 300.0 * heavy).max(1e-4)).pinned_particles(pins.iter().map(|p| p.0 as u32))
                .linear_damping(0.1).surface_collider(ColliderBuilder::ball(0.05).density(0.0).friction(args::f(c, "grip", 0.6)));
            let body = w.insert_soft_body(soft);
            taken.push(id.clone());
            size.push(edge * 12.0);
            blobs.push(Blob { id, class: weld.class, body, pins });
        }
        let secs = args::f(a, "secs", 4.0);
        let probe: Vec<Vec<Xf>> = (0..=24).map(|k| cast.at(secs * k as f32 / 24.0)).collect();
        let (mut verts, mut idx, mut low) = (Vec::new(), Vec::new(), 0f32);
        let mut movers = Vec::new();
        let mut still = Vec::new();
        for (i, id) in cast.ids.iter().enumerate() {
            if taken.contains(id) {
                continue;
            }
            let m = st.objs[id].whole();
            if m.nt() == 0 {
                continue;
            }
            let pts: Vec<Vector> = m.pos.iter().map(|p| vc(*p)).collect();
            let tri: Vec<[u32; 3]> = m.idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
            if probe.iter().any(|x| x[i] != Xf::ID) {
                if let Ok(c) = ColliderBuilder::trimesh(pts, tri) {
                    let b = w.insert(RigidBodyBuilder::kinematic_position_based(), c.friction(0.7)).0;
                    movers.push((i, b, true));
                }
                if with_cloth {
                    walls.push((soup(&m), 0.7, Ride::Track(i)));
                }
            } else {
                low = low.min(m.bounds().0[1]);
                if with_cloth {
                    still.extend(soup(&m));
                }
                let base = verts.len() as u32;
                verts.extend(pts);
                idx.extend(tri.iter().map(|t| t.map(|k| k + base)));
            }
        }
        if !still.is_empty() {
            walls.push((still, 0.7, Ride::Still));
        }
        let floor = (a["ground"] != false).then(|| args::f(a, "ground", low));
        if !idx.is_empty() && let Ok(c) = ColliderBuilder::trimesh(verts, idx) {
            w.insert(RigidBodyBuilder::fixed(), c.friction(0.7).restitution(0.1));
        }
        if let Some(g) = floor {
            w.insert(RigidBodyBuilder::fixed().translation(vc([0.0, g - 5.0, 0.0])), ColliderBuilder::cuboid(500.0, 5.0, 500.0).friction(0.8).restitution(0.1));
        }
        size.sort_by(f32::total_cmp);
        let typical = size.get(size.len() / 2).copied().unwrap_or(1.0);
        w.integration_parameters.length_unit = (typical * 1.2).clamp(0.02, 1.0);
        Ok(World { w, cast, lumps, blobs, sheets, walls, floor, movers, pieces, bits: Vec::new(), wind: num(a, "wind"), gust: args::f(a, "gust", 0.5) })
    }

    fn lead(&self, id: &str) -> usize {
        self.cast.ids.iter().position(|x| x == id).unwrap_or(0)
    }

    fn drive(&mut self, t: f32) {
        let at = self.cast.at(t);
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
        for k in 0..self.lumps.len() {
            let (id, live) = (self.lumps[k].ids[0].clone(), self.lumps[k].live);
            if live || self.lumps[k].broke.is_some() {
                continue;
            }
            let x = at[self.lead(&id)];
            let l = &mut self.lumps[k];
            let p = pose_of(&x) * Pose::from_translation(vc(l.centre));
            let b = &mut self.w.bodies[l.body];
            if t >= l.at {
                let (v, s) = (b.linvel(), b.angvel());
                b.set_body_type(RigidBodyType::Dynamic, true);
                b.set_linvel(v + vc(l.push), true);
                b.set_angvel(s + vc(l.turn), true);
                l.live = true;
                l.was = v3(v + vc(l.push));
            } else {
                b.set_next_kinematic_position(p);
            }
        }
        for s in &self.blobs {
            let x = at[self.cast.ids.iter().position(|i| *i == s.id).unwrap_or(0)];
            let soft = &mut self.w.soft_bodies[s.body];
            s.pins.iter().for_each(|(i, p)| soft.set_particle_kinematic_target(*i, vc(x.point(*p))));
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
                let shape = body_shape(hulls(std::slice::from_ref(m), *c), l.bounce * 0.6, l.grip, l.heavy);
                let h = self.w.insert(RigidBodyBuilder::dynamic().pose(here).linvel(vc(speed)).angvel(vc(mul(spin, 1.0))).ccd_enabled(true).angular_damping(0.4), shape).0;
                self.bits.push((name.clone(), *c, h));
            }
        }
    }

    pub fn run(mut self, secs: f32) -> Done {
        const EVERY: usize = 2;
        let fps = 1.0 / (DT * EVERY as f32);
        let frames = (secs * fps).ceil() as usize + 1;
        let mut keys: BTreeMap<String, Vec<Xf>> = BTreeMap::new();
        let mut soft: BTreeMap<String, Vec<Vec<V3>>> = BTreeMap::new();
        let mut t = 0f32;
        for f in 0..frames {
            for l in &self.lumps {
                let x = if l.broke.is_some() { GONE } else { xf_of(&(*self.w.bodies[l.body].position() * Pose::from_translation(vc(mul(l.centre, -1.0))))) };
                keys.entry(l.ids[0].clone()).or_default().push(x);
            }
            for (name, c, h) in &self.bits {
                keys.entry(name.clone()).or_insert_with(|| vec![GONE; f]).push(xf_of(&(*self.w.bodies[*h].position() * Pose::from_translation(vc(mul(*c, -1.0))))));
            }
            for s in &self.blobs {
                let b = &self.w.soft_bodies[s.body];
                soft.entry(s.id.clone()).or_default().push(s.class.iter().map(|k| v3(b.particle_position(*k as usize))).collect());
            }
            if f + 1 < frames {
                for _ in 0..EVERY {
                    self.drive(t + DT);
                    self.w.step();
                    t += DT;
                    self.burst(t);
                }
            }
        }
        let slow = |h: RigidBodyHandle| { let b = &self.w.bodies[h]; len(v3(b.linvel())) < 0.06 };
        let calm = self.lumps.iter().filter(|l| l.live && l.broke.is_none()).all(|l| slow(l.body)) && self.bits.iter().all(|b| slow(b.2));
        let lost = keys.iter().filter(|(_, l)| l.last().is_some_and(|x| *x != GONE && (!x.t[1].is_finite() || x.t[1] < -40.0))).map(|(k, _)| k.clone()).collect();
        let mut motions: BTreeMap<String, Arc<Motion>> = BTreeMap::new();
        for l in &self.lumps {
            let m = Arc::new(Motion { fps, keys: Keys::Rigid(keys.remove(&l.ids[0]).unwrap_or_default()) });
            l.ids.iter().for_each(|i| drop(motions.insert(i.clone(), m.clone())));
        }
        let shards = self.bits.iter().filter_map(|(n, _, _)| Some((n.clone(), Obj::new(self.pieces.remove(n)?.0)))).collect();
        motions.extend(keys.into_iter().map(|(k, l)| (k, Arc::new(Motion { fps, keys: Keys::Rigid(l) }))));
        if !self.sheets.is_empty() {
            let (walls, rides): (Vec<Wall>, Vec<Ride>) = std::mem::take(&mut self.walls).into_iter().map(|(t, g, r)| (Wall::new(t, g), r)).unzip();
            let place = |t: f32| -> Vec<Xf> {
                let at = self.cast.at(t);
                rides.iter().map(|r| match r {
                    Ride::Still => Xf::ID,
                    Ride::Track(i) => at[*i],
                    Ride::Key(n) => motions.get(n).and_then(|m| m.at(t)).unwrap_or(GONE),
                }).collect()
            };
            let done = crate::par::rows(self.sheets.len() as u32, &|k| {
                let s = &self.sheets[k as usize];
                let i = self.lead(&s.id);
                (s.id.clone(), s.run(frames, EVERY, &walls, &place, &|t| self.cast.at(t)[i], self.floor, self.wind, self.gust))
            });
            soft.extend(done);
        }
        motions.extend(soft.into_iter().map(|(k, l)| (k, Arc::new(Motion { fps, keys: Keys::Soft(l) }))));
        Done { motions, shards, breaks: self.lumps.iter().filter_map(|l| Some((l.ids[0].clone(), l.broke?))).collect(), calm, lost, told: Value::Null }
    }
}
