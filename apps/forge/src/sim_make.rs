use crate::args;
use crate::reel_cast::Cast;
use crate::sim::{Blob, DT, Lump, Ride, Sheet, World, num, vc};
use crate::sim_hits::Hits;
use crate::sim_soft::{Soft, held, pins};
use crate::stage::Stage;
use engine_api::{ApiError, Value};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use engine_core_sim::cloth::{Air, Cloth, Fabric};
use engine_core_sim::jelly::{Jelly, Recipe};
use engine_core_sim::wall::Wall;
use rapier3d::parry::transformation::vhacd::{VHACD, VHACDParameters};
use rapier3d::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

fn hull(l: &[Vector]) -> Option<SharedShape> {
    SharedShape::convex_hull(l).filter(|s| s.as_convex_polyhedron().is_some_and(|h| !h.faces().is_empty()))
}

fn slab(l: &[Vector]) -> (Pose, SharedShape) {
    let (at, b) = rapier3d::parry::utils::obb(l);
    let h = b.half_extents.max(Vector::splat(2e-4));
    (at, SharedShape::cuboid(h.x, h.y, h.z))
}

pub fn hulls(m: &[Mesh], centre: V3) -> Vec<(Pose, SharedShape)> {
    let mut out = Vec::new();
    for m in m {
        for s in crate::solid::solids(m, &[]).iter().flatten() {
            let (tris, closed) = (&s.tris, s.closed);
            let flat: Vec<V3> = tris.iter().flatten().map(|p| sub(*p, centre)).collect();
            let w = topo::weld(&flat, 1e-6);
            let mut pos: Vec<V3> = w.rep.iter().map(|r| flat[*r as usize]).collect();
            let pts: Vec<Vector> = pos.iter().map(|p| vc(*p)).collect();
            let Some(hull) = hull(&pts) else {
                out.push(slab(&pts));
                continue;
            };
            let own: f32 = tris.iter().map(|t| dot(sub(t[0], centre), cross(sub(t[1], centre), sub(t[2], centre))) / 6.0).sum::<f32>().abs();
            let full = hull.mass_properties(1.0).mass();
            if closed && own > 0.0 && full > own * 1.25 && tris.len() > 12 {
                let mut idx: Vec<[u32; 3]> = (0..tris.len() as u32).map(|t| [0, 1, 2].map(|k| w.class[(t * 3 + k) as usize])).collect();
                if idx.len() > 1600 {
                    crate::decim::decimate(&mut pos, &mut idx, 1600, f32::MAX, &|_| false);
                }
                let pts: Vec<Vector> = pos.iter().map(|p| vc(*p)).collect();
                let parts = VHACD::decompose(&VHACDParameters::default(), &pts, &idx, true).compute_exact_convex_hulls(&pts, &idx);
                out.extend(parts.into_iter().filter(|p| !p.0.is_empty()).map(|(l, tri)| match SharedShape::convex_mesh(l.clone(), &tri) { Some(s) => (Pose::identity(), s), None => slab(&l) }));
            } else {
                out.push((Pose::identity(), hull));
            }
        }
    }
    out
}

fn footed((at, s): (Pose, SharedShape)) -> (Pose, SharedShape) {
    let Some(h) = s.as_convex_polyhedron() else { return (at, s) };
    if h.faces().is_empty() {
        let (own, b) = slab(h.points());
        return (at * own, b);
    }
    let mut pos = h.points().to_vec();
    for f in h.faces().iter().filter(|f| f.num_vertices_or_edges > 4) {
        let ring: Vec<Vector> = h.vertices_adj_to_face()[f.first_vertex_or_edge as usize..][..f.num_vertices_or_edges as usize].iter().map(|i| h.points()[*i as usize]).collect();
        let (n, mid) = (f.normal, ring.iter().copied().sum::<Vector>() / ring.len() as f32);
        let most = |d: Vector| ring.iter().copied().max_by(|a, b| a.dot(d).total_cmp(&b.dot(d))).unwrap_or(mid);
        let u = ring.iter().map(|p| *p - mid).max_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap_or(Vector::X);
        if pos.iter().any(|p| (*p - mid).dot(n) > u.length() * 1e-3) {
            continue;
        }
        let feet = [u, n.cross(u), -u, -n.cross(u)].map(most);
        for p in &mut pos {
            let out = (0..4).map(|k| (*p - feet[k]).dot((feet[(k + 1) % 4] - feet[k]).cross(n).normalize_or_zero())).fold(0.0, f32::max);
            *p -= n * ((*p - mid).dot(n) + out * 0.035).max(0.0) * (out > 1e-6) as u8 as f32;
        }
    }
    (at, hull(&pos).unwrap_or(s))
}

fn convex(m: &Mesh) -> Option<SharedShape> {
    let all = crate::solid::solids(m, &[]);
    let [s] = all.iter().flatten().collect::<Vec<_>>()[..] else { return None };
    let own = s.tris.iter().map(|t| dot(t[0], cross(t[1], t[2])) / 6.0).sum::<f32>();
    let hull = hull(&s.tris.iter().flatten().map(|p| vc(*p)).collect::<Vec<_>>())?;
    (s.closed && hull.mass_properties(1.0).mass() < own * 1.02).then(|| footed((Pose::identity(), hull)).1)
}

pub fn body_shape(l: Vec<(Pose, SharedShape)>, bounce: f32, grip: f32, heavy: f32) -> ColliderBuilder {
    let mut flat: Vec<(Pose, SharedShape)> = l.into_iter().map(footed).collect();
    if flat.is_empty() {
        flat.push((Pose::identity(), SharedShape::ball(1e-3)));
    }
    ColliderBuilder::compound(flat).restitution(bounce).friction(grip).density(400.0 * heavy)
}

#[derive(Default)]
struct Ring {
    walls: Vec<Wall>,
    rides: Vec<Ride>,
    owners: Vec<Vec<(u32, String)>>,
}

impl Ring {
    fn add(&mut self, wall: Wall, ride: Ride, owner: Vec<(u32, String)>) {
        self.walls.push(wall);
        self.rides.push(ride);
        self.owners.push(owner);
    }
}

fn soup(m: &Mesh) -> Vec<[V3; 3]> {
    (0..m.nt()).map(|t| m.tri_pos(t)).collect()
}

fn fluff(st: &Stage) -> BTreeMap<&str, f32> {
    let mut out = BTreeMap::new();
    for f in st.furs.values() {
        let (high, mut from) = (f.depth(), 0);
        for (id, n) in &f.on {
            let own = &high[from.min(high.len())..(from + n).min(high.len())];
            from += n;
            out.insert(id.as_str(), own.iter().sum::<f32>() / own.len().max(1) as f32 * 0.5);
        }
    }
    out
}

fn lead_of(cast: &Cast, lumps: &[Lump], leads: &mut Vec<Ride>, who: &str) -> u32 {
    let ride = match cast.ids.iter().position(|x| x == who) {
        None => Ride::Still,
        Some(i) => lumps.iter().position(|l| l.ids.iter().any(|x| x == who)).map_or(Ride::Track(i), Ride::Lump),
    };
    leads.push(ride);
    leads.len() as u32 - 1
}

impl<'a> World<'a> {
    pub fn new(st: &'a Stage, a: &Value) -> Result<World<'a>, ApiError> {
        let cast = Cast::new(st, a)?;
        let mut w = PhysicsWorld::new();
        w.integration_parameters.dt = DT;
        w.integration_parameters.num_solver_iterations = 12;
        w.integration_parameters.contact_softness.natural_frequency = 120.0;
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
            let heavy = match b["mass"].as_f64().filter(|m| *m > 0.0) {
                Some(m) => (m as f32 / body_shape(hulls(&meshes, centre), 0.0, 0.0, 1.0 / 400.0).build().mass().max(1e-9) / 400.0).max(1e-5),
                None => heavy,
            };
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
                    for (k, s) in crate::frac::shatter(id, m, each, focus, args::u(b, "seed", 1), &mat, tile)?.into_iter().enumerate() {
                        let (l, h) = s.bounds();
                        let name = format!("{id}.shard.{k}");
                        let c = mul(add(l, h), 0.5);
                        shards.push((name.clone(), c));
                        pieces.insert(name, (s, c));
                    }
                }
            }
            let at = args::f(b, "at", 0.0).max(0.0);
            let rule = if args::b(b, "own", false) { CoefficientCombineRule::Max } else { CoefficientCombineRule::Average };
            let body = w.insert(RigidBodyBuilder::kinematic_position_based().translation(vc(centre)).ccd_enabled(true).can_sleep(true), body_shape(hulls(&meshes, centre), bounce, grip, heavy).restitution_combine_rule(rule)).0;
            taken.extend(ids.iter().cloned());
            lumps.push(Lump { ids, centre, body, at, push: num(b, "push"), turn: num(b, "turn"), bounce, grip, heavy, tough: args::f(b, "tough", 1.0), shards, live: false, broke: None, was: [0.0; 3] });
        }
        let list: Vec<&Value> = a["cloths"].as_array().into_iter().flatten().collect();
        let cords: Vec<&Value> = a["ropes"].as_array().into_iter().flatten().collect();
        let tanks: Vec<crate::sim_flow::Tank> = a["pours"].as_array().into_iter().flatten().map(crate::sim_flow::tank).collect();
        let wet = !tanks.is_empty();
        let (with_soft, seen) = (!list.is_empty() || !cords.is_empty() || wet, list.iter().any(|c| c["jelly"] != true) || !cords.is_empty() || wet || list.len() > 1);
        let (mut blobs, mut sheets, mut ring, mut leads): (Vec<Blob>, Vec<Sheet>, Ring, Vec<Ride>) = Default::default();
        let furry = fluff(st);
        if with_soft {
            for (k, l) in lumps.iter().enumerate() {
                let l: &Lump = l;
                let (mut all, mut owner) = (Vec::new(), Vec::new());
                for i in &l.ids {
                    owner.push((all.len() as u32, i.clone()));
                    all.extend(soup(&st.objs[i].whole()));
                }
                let mut wall = Wall::new(all, l.grip);
                wall.pad = l.ids.iter().filter_map(|i| furry.get(i.as_str()).copied()).fold(0.0, f32::max);
                ring.add(wall, Ride::Lump(k), owner);
            }
            for (n, (m, _)) in &pieces {
                ring.add(Wall::new(soup(m), 0.6), Ride::Shard(n.clone()), Vec::new());
            }
        }
        for c in list {
            let id = args::s(c, "id", "").to_string();
            let m = st.obj(&id)?.whole();
            if m.nt() == 0 {
                return Err(ApiError::bad_args(format!("{id} is empty")));
            }
            let lead = cast.ids.iter().position(|x| *x == id).unwrap_or(0);
            let weld = topo::weld(&m.pos, 1e-6);
            let pos: Vec<V3> = weld.rep.iter().map(|r| m.pos[*r as usize]).collect();
            let tris: Vec<[u32; 3]> = m.idx.chunks_exact(3).map(|t| [0, 1, 2].map(|k| weld.class[t[k] as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
            let (stiff, heavy, grip) = (args::f(c, "stiff", 0.3).clamp(0.0, 1.0), args::f(c, "heavy", 1.0).max(0.01), args::f(c, "grip", 0.5).max(0.0));
            let mut of = Soft::new(&id, weld.class, lead, c);
            taken.push(id.clone());
            size.push(dist(m.bounds().0, m.bounds().1));
            if c["jelly"] == true {
                let hold = held(&pos, &c["hold"]);
                of.until = c["hold"].as_array().into_iter().flatten().filter_map(|h| h["until"].as_f64()).map(|x| x as f32).fold(f32::MAX, f32::min);
                let jelly = Jelly::new(&pos, &tris, &hold.iter().map(|p| p.0).collect::<Vec<_>>(), Recipe { stiff, density: 1000.0 * heavy, grip, damp: args::f(c, "damp", 2.5).max(0.0), kick: c["spring"].as_f64().map(|x| x as f32), bounce: c["bounce"].as_f64().map(|x| x as f32), cells: args::u(c, "cells", 500).clamp(8, 6000) as usize });
                if seen {
                    of.wall = Some(ring.walls.len() as u32);
                    let mut wall = Wall::bent(soup(&m), grip);
                    wall.yields = true;
                    ring.add(wall, Ride::Still, vec![(0, id.clone())]);
                }
                blobs.push(Blob { of, jelly });
            } else {
                let pins = pins(&pos, &c["hold"], |who| Some(lead_of(&cast, &lumps, &mut leads, who)));
                of.worst = [1.0, 0.0, 0.0];
                if wet {
                    of.wall = Some(ring.walls.len() as u32);
                    let mut wall = Wall::bent(soup(&m), grip);
                    wall.limp = true;
                    wall.yields = true;
                    ring.add(wall, Ride::Still, vec![(0, id.clone())]);
                }
                let dry = Fabric { stiff, weight: 0.22 * heavy, thick: args::f(c, "thick", 0.0), grip };
                sheets.push(Sheet { of, cloth: Cloth::new(pos, tris, pins, dry), dry, nodes: weld.rep.clone() });
            }
        }
        let mut ropes = Vec::new();
        for c in cords {
            let mut l = crate::sim_rope::line(c, &mut |who| Some(lead_of(&cast, &lumps, &mut leads, who)))?;
            let f = l.rope.frames(&l.joints);
            l.skin.rebind(&f, &st.obj(&l.of.id)?.whole().pos);
            taken.push(l.of.id.clone());
            ropes.push(l);
        }
        let secs = args::f(a, "secs", 4.0);
        let probe: Vec<Vec<Xf>> = (0..=24).map(|k| cast.at(secs * k as f32 / 24.0)).collect();
        let (mut verts, mut idx, mut low) = (Vec::new(), Vec::new(), 0f32);
        let (mut movers, mut still, mut plain, mut hits) = (Vec::new(), Vec::new(), Vec::new(), Hits::default());
        let diced: BTreeSet<String> = a["wets"].as_array().into_iter().flatten().flat_map(|d| args::strs(d, "ids")).collect();
        let bent = if with_soft { cast.shapes(0.0)? } else { BTreeMap::new() };
        for (i, id) in cast.ids.iter().enumerate() {
            if taken.contains(id) || st.pools.contains_key(id) || st.sprays.contains_key(id) || st.furs.contains_key(id) {
                continue;
            }
            if let Some((p, _)) = bent.get(id) {
                let m = &st.objs[id].mesh;
                if m.nt() > 0 && p.len() == m.nv() {
                    let mut wall = Wall::bent((0..m.nt()).map(|k| m.tri(k).map(|v| p[v])).collect(), 1.0);
                    wall.pad = furry.get(id.as_str()).copied().unwrap_or(0.0);
                    ring.add(wall, Ride::Flesh(i), vec![(0, id.clone())]);
                }
            }
            let o = &st.objs[id];
            if o.inst.len() > 1 && o.inst.len() * o.mesh.nt() > crate::scene::CROWD {
                continue;
            }
            let m = o.whole();
            if m.nt() == 0 {
                continue;
            }
            let join = topo::weld(&m.pos, 1e-6);
            let mut pos: Vec<V3> = join.rep.iter().map(|r| m.pos[*r as usize]).collect();
            let mut tri: Vec<[u32; 3]> = m.idx.chunks_exact(3).map(|t| [0, 1, 2].map(|k| join.class[t[k] as usize])).collect();
            if diced.contains(id) {
                crate::decim::decimate(&mut pos, &mut tri, 0, 1e-5, &|_| false);
            }
            let pts: Vec<Vector> = pos.iter().map(|p| vc(*p)).collect();
            if probe.iter().any(|x| x[i] != Xf::ID) {
                if let Some(c) = convex(&m).map(ColliderBuilder::new).or_else(|| ColliderBuilder::trimesh(pts, tri).ok()) {
                    let (b, c) = w.insert(RigidBodyBuilder::kinematic_position_based(), c.friction(0.7));
                    movers.push((i, b, true));
                    hits.who.insert(c, Ride::Track(i));
                }
                if with_soft && !bent.contains_key(id) {
                    let mut wall = Wall::new(soup(&m), 1.0);
                    wall.pad = furry.get(id.as_str()).copied().unwrap_or(0.0);
                    ring.add(wall, Ride::Track(i), vec![(0, id.clone())]);
                }
            } else {
                low = low.min(m.bounds().0[1]);
                hits.still.push(i);
                if let Some(high) = furry.get(id.as_str()).filter(|_| with_soft && !bent.contains_key(id)) {
                    let mut wall = Wall::new(soup(&m), 1.0);
                    wall.pad = *high;
                    ring.add(wall, Ride::Still, vec![(0, id.clone())]);
                } else if with_soft && !bent.contains_key(id) {
                    plain.push((still.len() as u32, id.clone()));
                    still.extend(soup(&m));
                }
                let base = verts.len() as u32;
                verts.extend(pts);
                idx.extend(tri.iter().map(|t| t.map(|k| k + base)));
            }
        }
        if !still.is_empty() {
            ring.add(Wall::new(still, 1.0), Ride::Still, plain);
        }
        let ground = (a["ground"] != false).then(|| args::f(a, "ground", low));
        if !idx.is_empty() && let Ok(c) = ColliderBuilder::trimesh_with_flags(verts, idx, TriMeshFlags::FIX_INTERNAL_EDGES) {
            let c = w.insert(RigidBodyBuilder::fixed(), c.friction(0.7).restitution(0.1)).1;
            hits.who.insert(c, Ride::Still);
        }
        if let Some(g) = ground {
            hits.ground = Some(w.insert(RigidBodyBuilder::fixed().translation(vc([0.0, g - 5.0, 0.0])), ColliderBuilder::cuboid(500.0, 5.0, 500.0).friction(0.8).restitution(0.1)).1);
        }
        for (k, l) in lumps.iter().enumerate() {
            w.bodies[l.body].colliders().iter().for_each(|c| drop(hits.who.insert(*c, Ride::Lump(k))));
        }
        for l in &ropes {
            for e in l.rope.ends.iter().flatten() {
                if let Ride::Lump(k) = leads[e.lead as usize] {
                    w.bodies[lumps[k].body].set_angular_damping(2.0);
                }
            }
        }
        size.sort_by(f32::total_cmp);
        let typical = size.get(size.len() / 2).copied().unwrap_or(1.0);
        w.integration_parameters.length_unit = (typical * 1.2).clamp(0.02, 1.0);
        let damps = a["wets"].as_array().into_iter().flatten().flat_map(|d| args::strs(d, "ids").into_iter().filter_map(|i| Some((i.clone(), crate::sim_flow::damp(d, st.objs.get(&i)?.mesh.nv()))))).collect();
        let Ring { walls, rides, owners } = ring;
        Ok(World { w, cast, lumps, blobs, sheets, ropes, tanks, damps, owners, walls, rides, leads, movers, pieces, bits: Vec::new(), air: Air { wind: num(a, "wind"), gust: args::f(a, "gust", 0.5), ground }, floor_grip: 1.0, hits })
    }
}
