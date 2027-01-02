use crate::glb::Glb;
use glam::{Quat, Vec3};
use serde_json::Value;

const KEY: &str = "KHR_physics_rigid_bodies";
const SHAPES: &str = "KHR_implicit_shapes";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mix {
    Average,
    Minimum,
    Maximum,
    Multiply,
}

#[derive(Clone, Debug)]
pub enum Shape {
    Sphere(f32),
    Box(Vec3),
    Capsule { h: f32, top: f32, bottom: f32 },
    Cylinder { h: f32, top: f32, bottom: f32 },
    Plane { x: Option<f32>, z: Option<f32> },
    Mesh { points: Vec<[f32; 3]>, tris: Vec<[u32; 3]>, convex: bool },
}

#[derive(Clone, Debug)]
pub struct Motion {
    pub node: usize,
    pub kinematic: bool,
    pub mass: Option<f32>,
    pub center: Option<Vec3>,
    pub inertia: Option<(Vec3, Quat)>,
    pub linear: Vec3,
    pub angular: Vec3,
    pub gravity: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    pub of: Vec<String>,
    pub with: Option<Vec<String>>,
    pub not: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Collider {
    pub node: usize,
    pub offset: Vec3,
    pub shape: Shape,
    pub friction: f32,
    pub bounce: f32,
    pub friction_mix: Mix,
    pub bounce_mix: Mix,
    pub filter: Filter,
    pub trigger: bool,
}

#[derive(Clone, Debug)]
pub struct Limit {
    pub angular: bool,
    pub axes: Vec<usize>,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Debug)]
pub struct Drive {
    pub angular: bool,
    pub axis: usize,
    pub acceleration: bool,
    pub force: f32,
    pub position: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub node: usize,
    pub other: usize,
    pub collide: bool,
    pub limits: Vec<Limit>,
    pub drives: Vec<Drive>,
}

#[derive(Clone, Debug, Default)]
pub struct Physics {
    pub motions: Vec<Motion>,
    pub colliders: Vec<Collider>,
    pub joints: Vec<Joint>,
}

fn f(v: &Value) -> Option<f32> {
    v.as_f64().map(|x| x as f32).filter(|x| x.is_finite())
}

fn v3(v: &Value) -> Option<Vec3> {
    Some(Vec3::new(f(&v[0])?, f(&v[1])?, f(&v[2])?))
}

fn place(v: Vec3) -> Vec3 {
    Vec3::new(-v.x, v.y, v.z)
}

fn spin(v: Vec3) -> Vec3 {
    Vec3::new(v.x, -v.y, -v.z)
}

fn mix(v: &Value) -> Mix {
    match v.as_str() {
        Some("minimum") => Mix::Minimum,
        Some("maximum") => Mix::Maximum,
        Some("multiply") => Mix::Multiply,
        _ => Mix::Average,
    }
}

fn soup(g: &Glb, mesh: &Value, convex: bool) -> Result<Shape, String> {
    let (mut points, mut tris) = (Vec::new(), Vec::new());
    for p in mesh["primitives"].as_array().into_iter().flatten() {
        let solid = p["mode"].as_u64().unwrap_or(4) == 4;
        if !solid && !convex {
            continue;
        }
        let Some(i) = p["attributes"]["POSITION"].as_u64() else { continue };
        let (base, pos) = (points.len() as u32, g.floats(i as usize)?.1);
        points.extend(pos.chunks_exact(3).map(|c| [-c[0], c[1], c[2]]));
        let end = points.len() as u32;
        if solid {
            let idx = match p["indices"].as_u64() {
                Some(i) => g.uints(i as usize)?.1,
                None => (0..end - base).collect(),
            };
            tris.extend(idx.chunks_exact(3).map(|t| [t[0] + base, t[2] + base, t[1] + base]).filter(|t| t.iter().all(|v| *v < end)));
        }
    }
    if points.is_empty() || !convex && tris.is_empty() { Err("The collision mesh is empty".into()) } else { Ok(Shape::Mesh { points, tris, convex }) }
}

fn shape(g: &Glb, geo: &Value) -> Result<Shape, String> {
    if let Some(m) = geo["mesh"].as_u64() {
        return soup(g, g.arr("meshes").get(m as usize).ok_or("The collision mesh is out of range")?, geo["convexHull"].as_bool() == Some(true));
    }
    let s = geo["shape"].as_u64().and_then(|i| g.json["extensions"][SHAPES]["shapes"].get(i as usize)).ok_or("The collider has no shape")?;
    let kind = s["type"].as_str().unwrap_or("");
    let p = &s[kind];
    let tall = || (f(&p["height"]).unwrap_or(0.5), f(&p["radiusTop"]).unwrap_or(0.25), f(&p["radiusBottom"]).unwrap_or(0.25));
    Ok(match kind {
        "sphere" => Shape::Sphere(f(&p["radius"]).unwrap_or(0.5)),
        "box" => Shape::Box(v3(&p["size"]).unwrap_or(Vec3::ONE)),
        "capsule" => {
            let (h, top, bottom) = tall();
            Shape::Capsule { h, top, bottom }
        }
        "cylinder" => {
            let (h, top, bottom) = tall();
            Shape::Cylinder { h, top, bottom }
        }
        "plane" => Shape::Plane { x: f(&p["sizeX"]), z: f(&p["sizeZ"]) },
        _ => return Err(format!("Collision shape {kind} is not supported")),
    })
}

fn names(v: &Value) -> Option<Vec<String>> {
    Some(v.as_array()?.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
}

fn collider(g: &Glb, node: usize, c: &Value, trigger: bool) -> Result<Collider, String> {
    let top = &g.json["extensions"][KEY];
    let m = c["physicsMaterial"].as_u64().map_or(&Value::Null, |i| &top["physicsMaterials"][i as usize]);
    let w = c["collisionFilter"].as_u64().map_or(&Value::Null, |i| &top["collisionFilters"][i as usize]);
    let (still, slide) = (f(&m["staticFriction"]), f(&m["dynamicFriction"]));
    Ok(Collider {
        node,
        offset: Vec3::ZERO,
        shape: shape(g, &c["geometry"])?,
        friction: slide.or(still).unwrap_or(0.6),
        bounce: f(&m["restitution"]).unwrap_or(0.0),
        friction_mix: mix(&m["frictionCombine"]),
        bounce_mix: mix(&m["restitutionCombine"]),
        filter: Filter { of: names(&w["collisionSystems"]).unwrap_or_default(), with: names(&w["collideWithSystems"]), not: names(&w["notCollideWithSystems"]).unwrap_or_default() },
        trigger,
    })
}

fn joint(g: &Glb, node: usize, j: &Value) -> Option<Joint> {
    let d = &g.json["extensions"][KEY]["physicsJoints"][j["joint"].as_u64()? as usize];
    let other = j["connectedNode"].as_u64()? as usize;
    let turned = |angular: bool, axis: usize| angular != (axis == 0);
    let axes = |v: &Value| -> Vec<usize> { v.as_array().into_iter().flatten().filter_map(|x| x.as_u64().map(|x| x as usize).filter(|x| *x < 3)).collect() };
    let limits = d["limits"].as_array().into_iter().flatten().filter_map(|l| {
        let angular = l["angularAxes"].is_array();
        let axes = axes(if angular { &l["angularAxes"] } else { &l["linearAxes"] });
        let (lo, hi) = (f(&l["min"]).unwrap_or(f32::NEG_INFINITY), f(&l["max"]).unwrap_or(f32::INFINITY));
        let (min, max) = match axes.as_slice() {
            [] => return None,
            [a] => if turned(angular, *a) { (-hi, -lo) } else { (lo, hi) },
            _ => (-hi.abs(), hi.abs()),
        };
        Some(Limit { angular, axes, min, max })
    }).collect();
    let drives = d["drives"].as_array().into_iter().flatten().filter_map(|v| {
        let (angular, axis) = (v["type"].as_str() == Some("angular"), v["axis"].as_u64().filter(|a| *a < 3)? as usize);
        let k = if turned(angular, axis) { -1.0 } else { 1.0 };
        Some(Drive { angular, axis, acceleration: v["mode"].as_str() == Some("acceleration"), force: f(&v["maxForce"]).unwrap_or(f32::MAX), position: k * f(&v["positionTarget"]).unwrap_or(0.0), velocity: k * f(&v["velocityTarget"]).unwrap_or(0.0), stiffness: f(&v["stiffness"]).unwrap_or(0.0), damping: f(&v["damping"]).unwrap_or(0.0) })
    }).collect();
    Some(Joint { node, other, collide: j["enableCollision"].as_bool() == Some(true), limits, drives })
}

pub fn read(g: &Glb, notes: &mut Vec<String>) -> Option<Physics> {
    let mut out = Physics::default();
    let count = g.arr("nodes").len();
    for (node, n) in g.arr("nodes").iter().enumerate() {
        let e = &n["extensions"][KEY];
        if !e.is_object() {
            continue;
        }
        let m = &e["motion"];
        if m.is_object() {
            let inertia = v3(&m["inertiaDiagonal"]).map(|d| {
                let q = &m["inertiaOrientation"];
                let q = Quat::from_xyzw(f(&q[0]).unwrap_or(0.0), -f(&q[1]).unwrap_or(0.0), -f(&q[2]).unwrap_or(0.0), f(&q[3]).unwrap_or(1.0));
                (d, q.normalize())
            });
            out.motions.push(Motion { node, kinematic: m["isKinematic"].as_bool() == Some(true), mass: f(&m["mass"]), center: v3(&m["centerOfMass"]).map(place), inertia, linear: v3(&m["linearVelocity"]).map_or(Vec3::ZERO, place), angular: v3(&m["angularVelocity"]).map_or(Vec3::ZERO, spin), gravity: f(&m["gravityFactor"]).unwrap_or(1.0) });
        }
        for (key, trigger) in [("collider", false), ("trigger", true)] {
            if e[key]["geometry"].is_object() {
                match collider(g, node, &e[key], trigger) {
                    Ok(c) => out.colliders.push(c),
                    Err(why) => notes.push(format!("Node {node}: collider ignored: {why}")),
                }
            }
        }
        if e["joint"].is_object() {
            match joint(g, node, &e["joint"]).filter(|j| j.other < count) {
                Some(j) => out.joints.push(j),
                None => notes.push(format!("Node {node}: incomplete joint ignored")),
            }
        }
    }
    (!out.motions.is_empty() || !out.colliders.is_empty()).then_some(out)
}
