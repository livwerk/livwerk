use crate::blend::View;
use crate::blend_attr as attr;
use engine_api::ApiError;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

pub type M4 = [[f32; 4]; 4];

pub const ID4: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut r = [[0f32; 4]; 4];
    for (c, col) in r.iter_mut().enumerate() {
        for (row, x) in col.iter_mut().enumerate() {
            *x = (0..4).map(|k| a[k][row] * b[c][k]).sum();
        }
    }
    r
}

pub fn apply(m: &M4, p: [f32; 3]) -> [f32; 3] {
    let mut o = [0f32; 3];
    for (r, x) in o.iter_mut().enumerate() {
        *x = m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
    }
    o
}

pub fn invert(m: &M4) -> Option<M4> {
    let a: Vec<f64> = (0..16).map(|i| m[i / 4][i % 4] as f64).collect();
    let at = |c: usize, r: usize| a[c * 4 + r];
    let mut inv = [[0f64; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            let (cs, rs): (Vec<usize>, Vec<usize>) = ((0..4).filter(|x| *x != r).collect(), (0..4).filter(|x| *x != c).collect());
            let d3 = |i: usize, j: usize| at(cs[i], rs[j]);
            let det = d3(0, 0) * (d3(1, 1) * d3(2, 2) - d3(1, 2) * d3(2, 1)) - d3(0, 1) * (d3(1, 0) * d3(2, 2) - d3(1, 2) * d3(2, 0)) + d3(0, 2) * (d3(1, 0) * d3(2, 1) - d3(1, 1) * d3(2, 0));
            inv[c][r] = if (r + c) % 2 == 0 { det } else { -det };
        }
    }
    let det: f64 = (0..4).map(|k| at(k, 0) * inv[0][k]).sum();
    if det.abs() < 1e-30 {
        return None;
    }
    Some(inv.map(|col| col.map(|x| (x / det) as f32)))
}

fn rot_axis(axis: usize, ang: f32) -> M4 {
    let (s, c) = ang.sin_cos();
    let mut m = ID4;
    let (i, j) = match axis {
        0 => (1, 2),
        1 => (2, 0),
        _ => (0, 1),
    };
    m[i][i] = c;
    m[j][j] = c;
    m[i][j] = s;
    m[j][i] = -s;
    m
}

pub(crate) fn euler(e: &[f32], mode: i64) -> M4 {
    let order: [usize; 3] = match mode {
        2 => [0, 2, 1],
        3 => [1, 0, 2],
        4 => [1, 2, 0],
        5 => [2, 0, 1],
        6 => [2, 1, 0],
        _ => [0, 1, 2],
    };
    let r = |k: usize| rot_axis(order[k], e[order[k]]);
    mul(&r(2), &mul(&r(1), &r(0)))
}

pub(crate) fn quat(q: &[f32]) -> M4 {
    let l = (q.iter().map(|x| x * x).sum::<f32>()).sqrt();
    if l < 1e-12 {
        return ID4;
    }
    let (w, x, y, z) = (q[0] / l, q[1] / l, q[2] / l, q[3] / l);
    let mut m = ID4;
    m[0] = [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y), 0.0];
    m[1] = [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x), 0.0];
    m[2] = [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y), 0.0];
    m
}

pub(crate) fn axis_angle(axis: &[f32], ang: f32) -> M4 {
    let l = (axis.iter().map(|x| x * x).sum::<f32>()).sqrt();
    if l < 1e-12 {
        return ID4;
    }
    let (h, s) = ((ang * 0.5).cos(), (ang * 0.5).sin() / l);
    quat(&[h, axis[0] * s, axis[1] * s, axis[2] * s])
}

pub(crate) fn local(ob: &View) -> Result<M4, ApiError> {
    let mode = ob.int("rotmode")?;
    let (r, d) = match mode {
        m if m > 0 => (euler(&ob.f32n("rot", 3)?, m), euler(&ob.f32n("drot", 3)?, m)),
        -1 => (axis_angle(&ob.f32n("rotAxis", 3)?, ob.f32("rotAngle")?), axis_angle(&ob.f32n("drotAxis", 3)?, ob.f32("drotAngle")?)),
        _ => (quat(&ob.f32n("quat", 4)?), quat(&ob.f32n("dquat", 4)?)),
    };
    let rot = mul(&d, &r);
    let (size, dscale) = (ob.f32n("size", 3)?, ob.f32n(if ob.has("dscale") { "dscale" } else { "dsize" }, 3)?);
    let (loc, dloc) = (ob.f32n("loc", 3)?, ob.f32n("dloc", 3)?);
    let mut m = ID4;
    for c in 0..3 {
        let s = size[c] * dscale[c];
        for row in 0..3 {
            m[c][row] = rot[c][row] * s;
        }
    }
    m[3] = [loc[0] + dloc[0], loc[1] + dloc[1], loc[2] + dloc[2], 1.0];
    Ok(m)
}

pub fn world(ob: &View) -> Result<M4, ApiError> {
    let mut chain = vec![*ob];
    while let Some(p) = chain.last().unwrap().deref("parent", "Object")? {
        if chain.len() > 64 {
            return Err(bad("More than 64 levels of parents (or a loop)"));
        }
        chain.push(p);
    }
    let mut m = ID4;
    for (i, o) in chain.iter().enumerate().rev() {
        if i + 1 < chain.len() {
            let pt = o.int("partype")?;
            if pt != 0 {
                return Err(bad(format!("Object {} hangs on a bone or vertex of its parent (partype {pt}), which is not supported", crate::cmd_blend::id_name(o)?)));
            }
            let pi = o.f32n("parentinv", 16)?;
            let pinv: M4 = [[pi[0], pi[1], pi[2], pi[3]], [pi[4], pi[5], pi[6], pi[7]], [pi[8], pi[9], pi[10], pi[11]], [pi[12], pi[13], pi[14], pi[15]]];
            m = mul(&m, &pinv);
        }
        m = mul(&m, &local(o)?);
    }
    Ok(m)
}

#[derive(Clone, Default)]
pub struct BMesh {
    pub pos: Vec<[f32; 3]>,
    pub faces: Vec<Vec<u32>>,
    pub uv: Option<Vec<Vec<[f32; 2]>>>,
    pub uv_names: Vec<String>,
    pub vgroups: usize,
    pub shape_keys: usize,
    pub notes: Vec<String>,
}

fn i32s(b: &[u8], le: bool) -> Vec<i32> {
    b.chunks_exact(4).map(|c| { let a = [c[0], c[1], c[2], c[3]]; if le { i32::from_le_bytes(a) } else { i32::from_be_bytes(a) } }).collect()
}

fn f32s(b: &[u8], le: bool) -> Vec<f32> {
    i32s(b, le).into_iter().map(|x| f32::from_bits(x as u32)).collect()
}

pub fn read_mesh(me: &View) -> Result<BMesh, ApiError> {
    let b = me.b;
    let [nv, _, nf, nl] = attr::counts(me)?;
    let attrs = attr::all(me)?;
    let Some(pa) = attr::find(&attrs, attr::POINT, "position", attr::FLOAT3) else {
        return Err(bad("The mesh has no position layer: files before 3.5 keep vertices in MVert, which this reader does not support").hint("file.load with scene: true reads the old layout; or open and save it again in Blender 4.x"));
    };
    let mut pos: Vec<[f32; 3]> = (0..nv).map(|i| pa.f32s::<3>(i)).collect();
    let offs_name = me.pick(&["poly_offset_indices", "face_offset_indices"]).ok_or_else(|| bad("The mesh has no face offsets (layout not supported yet)"))?;
    let offs = if nf == 0 { vec![0] } else { i32s(b.bytes_at(me.ptr(offs_name)?).ok_or_else(|| bad("The face offsets have no data"))?, b.le) };
    let cv: Vec<i32> = match attr::find(&attrs, attr::CORNER, ".corner_vert", attr::INT32) {
        Some(a) => (0..nl).map(|i| a.u32(i) as i32).collect(),
        None if nl == 0 => Vec::new(),
        None => return Err(bad("The mesh has no .corner_vert layer (layout before 3.6, not supported by this reader)").hint("file.load with scene: true reads the old layout")),
    };
    if offs.len() < nf + 1 || cv.len() < nl {
        return Err(bad("The face offsets or corner vertices are shorter than their counts"));
    }
    let mut faces = Vec::with_capacity(nf);
    for f in 0..nf {
        let (s, e) = (offs[f], offs[f + 1]);
        if s < 0 || e < s || e as usize > nl {
            return Err(bad(format!("Face {f}: offset out of range")));
        }
        let vs: Vec<u32> = cv[s as usize..e as usize].iter().map(|v| *v as u32).collect();
        if vs.iter().any(|v| *v as usize >= nv) {
            return Err(bad(format!("Face {f}: vertex out of range")));
        }
        faces.push(vs);
    }
    let uv_names = attr::uvs(&attrs).iter().map(|a| a.name.clone()).collect();
    let uv = attr::uv(me, &attrs, false)?.map(|a| (0..nf).map(|f| (offs[f] as usize..offs[f + 1] as usize).map(|c| a.f32s::<2>(c)).collect()).collect());
    let vgroups = if me.has("vertex_group_names") { me.list("vertex_group_names", "bDeformGroup", 100_000)?.len() } else { 0 };
    let mut notes = Vec::new();
    let mut shape_keys = 0;
    if let Some(key) = me.deref("key", "Key")? {
        let kbs = key.list("block", "KeyBlock", 100_000)?;
        shape_keys = kbs.len();
        let refkey = key.ptr("refkey")?;
        let ref_at = b.block_at(refkey).map(|k| k.start);
        let refv = kbs.iter().find(|k| Some(k.at) == ref_at).or(kbs.first());
        if let Some(r) = refv {
            let base = f32s(b.bytes_at(r.ptr("data")?).unwrap_or(&[]), b.le);
            if base.len() >= nv * 3 {
                pos = (0..nv).map(|i| [base[3 * i], base[3 * i + 1], base[3 * i + 2]]).collect();
            }
            for k in &kbs {
                let w = k.f32("curval")?;
                if w == 0.0 || k.at == r.at {
                    continue;
                }
                if !k.text("vgroup")?.is_empty() {
                    notes.push(format!("Shape key {} is limited to a vertex group and was not applied", k.text("name")?));
                    continue;
                }
                let rel = kbs.get(k.int("relative")?.max(0) as usize).unwrap_or(r);
                let (kd, rd) = (f32s(b.bytes_at(k.ptr("data")?).unwrap_or(&[]), b.le), f32s(b.bytes_at(rel.ptr("data")?).unwrap_or(&[]), b.le));
                if kd.len() >= nv * 3 && rd.len() >= nv * 3 {
                    for (i, p) in pos.iter_mut().enumerate() {
                        for c in 0..3 {
                            p[c] += w * (kd[3 * i + c] - rd[3 * i + c]);
                        }
                    }
                    notes.push(format!("Shape key {} was applied with weight {w}", k.text("name")?));
                }
            }
        }
    }
    Ok(BMesh { pos, faces, uv, uv_names, vgroups, shape_keys, notes })
}
