use crate::glb::Glb;
use crate::gshead::{GsHead, SH_HIGH, Shading};
use crate::model::{MeshPart, Node};
use engine_core_base::fm;
use glam::{Quat, Vec3};
use serde_json::Value;

pub const HOST: &str = "@splat";
const KEY: &str = "KHR_gaussian_splatting";
const SH0: f32 = 0.282_094_8;
const SH1: f32 = 0.488_602_5;
const REACH: f32 = 3.0;

pub struct Cloud {
    pub pos: Vec<[f32; 3]>,
    pub rot: Vec<[f32; 4]>,
    pub scale: Vec<[f32; 3]>,
    pub opacity: Vec<f32>,
    pub sh: Vec<Vec<[f32; 3]>>,
    pub linear: bool,
}

pub fn is_splat(prim: &Value) -> bool {
    prim["extensions"][KEY].is_object()
}

pub fn read(g: &Glb, prim: &Value) -> Result<Cloud, String> {
    let (e, at) = (&prim["extensions"][KEY], &prim["attributes"]);
    if let Some(k) = e["kernel"].as_str().filter(|k| *k != "ellipse") {
        return Err(format!("Splat kernel {k} is not supported (use ellipse)"));
    }
    let get = |k: &str, n: usize| -> Result<Option<Vec<f32>>, String> {
        let v = at.get(format!("{KEY}:{k}")).or_else(|| at.get(k)).and_then(Value::as_u64);
        let Some(i) = v else { return Ok(None) };
        let (nc, d) = g.floats(i as usize)?;
        if nc == n { Ok(Some(d)) } else { Err(format!("Splat attribute {k} has {nc} components, needs {n}")) }
    };
    let must = |k: &str, n: usize| get(k, n)?.ok_or_else(|| format!("Splats lack attribute {k}"));
    let v3 = |d: Vec<f32>| -> Vec<[f32; 3]> { d.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect() };
    let (pos, scale, opacity) = (v3(must("POSITION", 3)?), v3(must("SCALE", 3)?), must("OPACITY", 1)?);
    let rot: Vec<[f32; 4]> = must("ROTATION", 4)?.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
    let mut sh = vec![v3(must("SH_DEGREE_0_COEF_0", 3)?)];
    for l in 1..=3usize {
        let mut one = Vec::new();
        for k in 0..2 * l + 1 {
            one.extend(get(&format!("SH_DEGREE_{l}_COEF_{k}"), 3)?.map(v3));
        }
        if one.len() != 2 * l + 1 {
            break;
        }
        sh.extend(one);
    }
    let n = pos.len();
    if n == 0 || scale.len() != n || opacity.len() != n || rot.len() != n || sh.iter().any(|s| s.len() != n) {
        return Err("Splat attributes differ in number (or there are none)".into());
    }
    Ok(Cloud { pos, rot, scale, opacity, sh, linear: e["colorSpace"].as_str().is_some_and(|s| s.starts_with("lin_")) })
}

fn decoded(x: f32) -> f32 {
    if x <= 0.04045 { x.max(0.0) / 12.92 } else { fm::powf((x + 0.055) / 1.055, 2.4) }
}

fn flip(p: Vec3) -> Vec3 {
    Vec3::new(-p.x, p.y, p.z)
}

fn host(c: &Cloud, node: usize, nodes: &mut Vec<Node>) -> (MeshPart, Vec3, f32) {
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (p, s) in c.pos.iter().zip(&c.scale) {
        let (p, r) = (Vec3::from(*p), Vec3::splat(REACH * s[0].max(s[1]).max(s[2])));
        (lo, hi) = (lo.min(p - r), hi.max(p + r));
    }
    let mid = (lo + hi) * 0.5;
    let l = (hi - lo).length().max(1e-3);
    let a = mid - Vec3::new(l, l, 0.0) / 3.0;
    let mut at = vec![a, a + Vec3::X * l, a + Vec3::Y * l];
    for k in 0..8 {
        let p = Vec3::new([lo.x, hi.x][k & 1], [lo.y, hi.y][k >> 1 & 1], [lo.z, hi.z][k >> 2]);
        at.push(p);
        nodes.push(Node { name: format!("{HOST}{node}.{k}"), parent: node as i32, t: flip(p), r: Quat::IDENTITY, s: Vec3::ONE });
    }
    let n = at.len();
    let part = MeshPart {
        name: format!("{HOST}{node}"),
        node,
        material: -1,
        skin: -1,
        positions: at.iter().map(|p| flip(*p).to_array()).collect(),
        normals: vec![[0.0, 0.0, 1.0]; n],
        uvs: vec![[0.0; 2]; n],
        joints: vec![[0; 4]; n],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; n],
        indices: vec![0, 1, 2],
        morphs: Vec::new(),
        morph_default: Vec::new(),
        dirs: Vec::new(),
        colors: Vec::new(),
    };
    (part, mid, l)
}

pub fn build(clouds: &[(usize, Cloud)], nodes: &mut Vec<Node>) -> (Vec<MeshPart>, GsHead) {
    let total: usize = clouds.iter().map(|c| c.1.pos.len()).sum();
    let high = clouds.iter().map(|c| c.1.sh.len().saturating_sub(4)).max().unwrap_or(0);
    let mut h = GsHead {
        name: HOST.into(),
        topo: HOST.into(),
        verts: clouds.len() * 11,
        shading: Shading::Baked,
        hide_mats: Vec::new(),
        tri_verts: Vec::with_capacity(total),
        rest_scale: vec![1.0; total],
        local_pos: Vec::with_capacity(total),
        local_rot: Vec::with_capacity(total),
        local_scale: Vec::with_capacity(total),
        opacity: Vec::with_capacity(total),
        albedo: Vec::with_capacity(total),
        local_normal: vec![[0.0, 0.0, 1.0]; total],
        local_tangent: vec![[1.0, 0.0, 0.0]; total],
        pbr: vec![[0.0; 4]; total],
        kind: Vec::with_capacity(total),
        sh_res: vec![[0.0; 3]; total],
        sh1: Vec::with_capacity(total),
        sh_high: Vec::with_capacity(if high > 0 { total * SH_HIGH * 3 } else { 0 }),
        alt: None,
        bind_mode: vec![2; total],
        rest_tri: Vec::with_capacity(total),
        mesh_host: true,
        flags: vec![0; total],
    };
    let mut parts = Vec::new();
    for (k, (node, c)) in clouds.iter().enumerate() {
        let (part, mid, l) = host(c, *node, nodes);
        parts.push(part);
        let base = (k * 11) as u32;
        for i in 0..c.pos.len() {
            h.tri_verts.push([base, base + 1, base + 2]);
            h.rest_tri.push([l, 0.0, l]);
            h.local_pos.push((Vec3::from(c.pos[i]) - mid).to_array());
            let q = Quat::from_array(c.rot[i]);
            h.local_rot.push(if q.length_squared() > 1e-8 { q.normalize().to_array() } else { [0.0, 0.0, 0.0, 1.0] });
            h.local_scale.push(c.scale[i].map(|s| s.max(1e-7)));
            let o = c.opacity[i].clamp(0.0, 1.0);
            h.opacity.push(o);
            h.kind.push((o > 0.5) as u8);
            h.albedo.push(c.sh[0][i].map(|x| { let v = 0.5 + SH0 * x; if c.linear { v.max(0.0) } else { decoded(v) } }));
            let one = |k: usize, s: f32| c.sh.get(k).map_or([0.0; 3], |v| v[i].map(|x| x * s));
            let (x, y, z) = (one(3, SH1), one(1, SH1), one(2, -SH1));
            h.sh1.push([x[0], x[1], x[2], y[0], y[1], y[2], z[0], z[1], z[2]]);
            if high > 0 {
                (0..SH_HIGH).for_each(|k| h.sh_high.extend(one(4 + k, 1.0)));
            }
        }
    }
    (parts, h)
}
