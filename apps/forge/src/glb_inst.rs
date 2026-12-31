use crate::glb_out::Out;
use crate::q;
use crate::stage::Obj;
use engine_api::{Value, json};
use engine_core_mesh::v::{V3, add, mul, sub};
use engine_core_mesh::{Mesh, Xf};

pub struct Group {
    pub mesh: Mesh,
    pub at: Vec<Xf>,
}

pub fn groups(ob: &Obj, on: bool) -> Vec<Group> {
    let places = ob.places();
    if places.len() == 1 {
        return vec![Group { mesh: ob.mesh.clone(), at: places }];
    }
    let flip = Xf::scale([-1.0, 1.0, 1.0]);
    let (mut same, mut mirrored, mut rest) = (Vec::new(), Vec::new(), Mesh::new());
    for x in places {
        let m = x.mul(flip);
        if on && q::decompose(x).is_some() {
            same.push(x);
        } else if on && q::decompose(m).is_some() {
            mirrored.push(m);
        } else {
            rest.append(&ob.mesh, x);
        }
    }
    let mut out = Vec::new();
    if !same.is_empty() {
        out.push(Group { mesh: ob.mesh.clone(), at: same });
    }
    if !mirrored.is_empty() {
        let mut mesh = ob.mesh.clone();
        mesh.transform(flip);
        out.push(Group { mesh, at: mirrored });
    }
    if rest.nt() > 0 {
        out.push(Group { mesh: rest, at: vec![Xf::ID] });
    }
    out
}

pub fn attach(o: &mut Out, node: &mut Value, at: &[Xf], inner: Xf) {
    let (mut t, mut r, mut s) = (Vec::new(), Vec::new(), Vec::new());
    for x in at {
        let (a, b, c) = q::decompose(x.mul(inner)).unwrap_or((x.t, q::QID, [1.0; 3]));
        t.extend([-a[0], a[1], a[2]]);
        r.extend([b[0], -b[1], -b[2], b[3]]);
        s.extend(c);
    }
    let mut attrs = json!({"TRANSLATION": o.floats(&t, "VEC3", 3, false, None)});
    if r.chunks_exact(4).any(|x| x != [0.0, 0.0, 0.0, 1.0] && x != [0.0, -0.0, -0.0, 1.0]) {
        attrs["ROTATION"] = json!(o.floats(&r, "VEC4", 4, false, None));
    }
    if s.iter().any(|x| (x - 1.0).abs() > 1e-6) {
        attrs["SCALE"] = json!(o.floats(&s, "VEC3", 3, false, None));
    }
    node["extensions"]["EXT_mesh_gpu_instancing"] = json!({"attributes": attrs});
}

pub fn read(g: &engine_assets::glb::Glb, node: &Value) -> Result<Vec<Xf>, String> {
    let a = &node["extensions"]["EXT_mesh_gpu_instancing"]["attributes"];
    let get = |k: &str| -> Result<Vec<f32>, String> { a[k].as_u64().map_or(Ok(Vec::new()), |i| g.floats(i as usize).map(|x| x.1)) };
    let (t, r, s) = (get("TRANSLATION")?, get("ROTATION")?, get("SCALE")?);
    let n = (t.len() / 3).max(r.len() / 4).max(s.len() / 3);
    Ok((0..n).map(|i| {
        let v = |l: &[f32], d: f32| if l.len() >= i * 3 + 3 { [l[i * 3], l[i * 3 + 1], l[i * 3 + 2]] } else { [d; 3] };
        let q = if r.len() >= i * 4 + 4 { [r[i * 4], r[i * 4 + 1], r[i * 4 + 2], r[i * 4 + 3]] } else { q::QID };
        q::compose(v(&t, 0.0), q::normalize(q), v(&s, 1.0))
    }).collect())
}

#[derive(Clone, Copy)]
pub struct Quant {
    pub c: V3,
    pub s: f32,
}

impl Quant {
    pub fn of(m: &Mesh) -> Option<Quant> {
        if m.skinned() || !m.morphs.is_empty() || m.nv() == 0 {
            return None;
        }
        let (lo, hi) = m.bounds();
        let e = sub(hi, lo);
        Some(Quant { c: mul(add(lo, hi), 0.5), s: (e[0].max(e[1]).max(e[2]) * 0.5).max(1e-6) })
    }

    pub fn xf(&self) -> Xf {
        Xf { t: self.c, ..Xf::scale([self.s; 3]) }
    }

    pub fn attrs(&self, o: &mut Out, m: &Mesh, verts: &[usize]) -> Value {
        let k = |x: f32| (x * 32767.0).round().clamp(-32767.0, 32767.0) as i16;
        let (mut lo, mut hi) = ([i16::MAX; 3], [i16::MIN; 3]);
        let mut b = Vec::with_capacity(verts.len() * 8);
        for v in verts {
            let p = mul(sub(m.pos[*v], self.c), 1.0 / self.s);
            let q = [k(-p[0]), k(p[1]), k(p[2])];
            for a in 0..3 {
                (lo[a], hi[a]) = (lo[a].min(q[a]), hi[a].max(q[a]));
                b.extend_from_slice(&q[a].to_le_bytes());
            }
            b.extend_from_slice(&[0, 0]);
        }
        let pos = o.packed(&b, 8, json!({"componentType": 5122, "normalized": true, "count": verts.len(), "type": "VEC3", "min": lo, "max": hi}));
        let n8 = |x: f32| (x * 127.0).round().clamp(-127.0, 127.0) as i8 as u8;
        let b: Vec<u8> = verts.iter().flat_map(|v| { let n = m.nrm[*v]; [n8(-n[0]), n8(n[1]), n8(n[2]), 0] }).collect();
        let nrm = o.packed(&b, 4, json!({"componentType": 5120, "normalized": true, "count": verts.len(), "type": "VEC3"}));
        let mut out = json!({"POSITION": pos, "NORMAL": nrm});
        if verts.iter().any(|v| m.uv[*v] != [0.0; 2]) {
            out["TEXCOORD_0"] = json!(if verts.iter().all(|v| m.uv[*v].iter().all(|x| (0.0..=1.0).contains(x))) {
                let b: Vec<u8> = verts.iter().flat_map(|v| m.uv[*v]).flat_map(|x| ((x * 65535.0).round() as u16).to_le_bytes()).collect();
                o.packed(&b, 4, json!({"componentType": 5123, "normalized": true, "count": verts.len(), "type": "VEC2"}))
            } else {
                let uv: Vec<f32> = verts.iter().flat_map(|v| m.uv[*v]).collect();
                o.floats(&uv, "VEC2", 2, false, Some(34962))
            });
        }
        out
    }
}
