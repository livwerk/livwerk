use crate::blend::View;
use crate::blend_mesh::{BMesh, M4, apply, invert, mul, world};
use crate::blend_smesh::SMesh;
use engine_api::ApiError;

const AXIS_X: i64 = 1 << 3;
const MIRROR_U: i64 = 1 << 1;
const MIRROR_V: i64 = 1 << 2;
const NO_MERGE: i64 = 1 << 7;
const BISECT: i64 = 0b111111 << 8;
const UDIM: i64 = 1 << 14;
const VGROUP: i64 = 1 << 6;

pub fn apply_mirror(mesh: &mut BMesh, ob: &View, md: &View) -> Result<(), ApiError> {
    let flag = md.int("flag")?;
    if flag & BISECT != 0 {
        return Err(ApiError::new("bad_file", "The mirror modifier bisects the mesh, which is not supported yet").hint("Apply this modifier in Blender and save again"));
    }
    let tol = md.f32("tolerance")?;
    let legacy = !md.has("use_correct_order_on_merge") || md.int("use_correct_order_on_merge")? == 0;
    let (uvo, uvc) = (md.f32n("uv_offset", 2)?, md.f32n("uv_offset_copy", 2)?);
    let rel: Option<(M4, M4)> = match md.deref("mirror_ob", "Object")? {
        Some(mo) => {
            let tmp = mul(&invert(&world(&mo)?).ok_or_else(|| ApiError::new("bad_file", "The matrix of the mirror object cannot be inverted"))?, &world(ob)?);
            Some((tmp, invert(&tmp).ok_or_else(|| ApiError::new("bad_file", "The relative mirror matrix cannot be inverted"))?))
        }
        None => None,
    };
    for axis in 0..3 {
        if flag & (AXIS_X << axis) == 0 {
            continue;
        }
        let mut s = crate::blend_mesh::ID4;
        s[axis][axis] = -1.0;
        let mtx = match &rel {
            Some((tmp, itmp)) => mul(itmp, &mul(&s, tmp)),
            None => s,
        };
        one_axis(mesh, &mtx, if flag & NO_MERGE == 0 { Some(tol) } else { None }, legacy, flag, &uvo, &uvc);
    }
    Ok(())
}

fn one_axis(m: &mut BMesh, mtx: &M4, merge: Option<f32>, legacy: bool, flag: i64, uvo: &[f32], uvc: &[f32]) {
    let n = m.pos.len();
    let mut pos = m.pos.clone();
    pos.extend(m.pos.iter().map(|p| apply(mtx, *p)));
    let mut target: Vec<usize> = (0..2 * n).collect();
    if let Some(tol) = merge {
        for i in 0..n {
            let (a, b) = (pos[i], pos[n + i]);
            let d2 = (0..3).map(|c| (a[c] - b[c]) * (a[c] - b[c])).sum::<f32>();
            if d2 < tol * tol {
                let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
                pos[i] = mid;
                pos[n + i] = mid;
                if legacy {
                    target[i] = n + i;
                } else {
                    target[n + i] = i;
                }
            }
        }
    }
    let mut remap = vec![u32::MAX; 2 * n];
    let mut out_pos = Vec::with_capacity(2 * n);
    for i in 0..2 * n {
        if target[i] == i {
            remap[i] = out_pos.len() as u32;
            out_pos.push(pos[i]);
        }
    }
    let nf = m.faces.len();
    let mut faces = m.faces.clone();
    let mut uvs = m.uv.clone();
    for f in 0..nf {
        let src = &m.faces[f];
        let mut vs: Vec<u32> = src.iter().map(|v| *v + n as u32).collect();
        vs[1..].reverse();
        faces.push(vs);
        if let Some(u) = uvs.as_mut() {
            let mut fu: Vec<[f32; 2]> = u[f].iter().map(|t| mirror_uv(*t, flag, uvo, uvc)).collect();
            fu[1..].reverse();
            u.push(fu);
        }
    }
    let mut out_faces = Vec::with_capacity(faces.len());
    let mut out_uv: Option<Vec<Vec<[f32; 2]>>> = uvs.as_ref().map(|_| Vec::new());
    for (fi, f) in faces.iter().enumerate() {
        let mapped = f.iter().all(|v| target[*v as usize] != *v as usize);
        if mapped {
            continue;
        }
        let mut vs = Vec::with_capacity(f.len());
        let mut keep = Vec::with_capacity(f.len());
        for (k, v) in f.iter().enumerate() {
            let t = remap[target[*v as usize]];
            if vs.last() != Some(&t) {
                vs.push(t);
                keep.push(k);
            }
        }
        while vs.len() > 1 && vs.first() == vs.last() {
            vs.pop();
            keep.pop();
        }
        if vs.len() < 3 {
            continue;
        }
        out_faces.push(vs);
        if let (Some(o), Some(u)) = (out_uv.as_mut(), uvs.as_ref()) {
            o.push(keep.iter().map(|k| u[fi][*k]).collect());
        }
    }
    m.pos = out_pos;
    m.faces = out_faces;
    m.uv = out_uv;
}

fn mirror_uv(t: [f32; 2], flag: i64, uvo: &[f32], uvc: &[f32]) -> [f32; 2] {
    let mut o = t;
    for (c, bit) in [(0, MIRROR_U), (1, MIRROR_V)] {
        if flag & bit != 0 {
            o[c] = if flag & UDIM != 0 { t[c].ceil() - t[c] % 1.0 + uvo[c] } else { 1.0 - t[c] + uvo[c] };
        }
        o[c] += uvc[c];
    }
    o
}

pub fn vgroup_mix(a: u8, b: u8) -> u8 {
    if a == 2 || b == 2 { 2 } else { a ^ b }
}

pub fn mirror_smesh(sm: &SMesh, ob: &View, md: &View) -> Result<(SMesh, Vec<(u32, u8)>), ApiError> {
    let flag = md.int("flag")?;
    if flag & BISECT != 0 {
        return Err(ApiError::new("bad_file", "The mirror modifier bisects the mesh, which is not supported yet"));
    }
    let tol = md.f32("tolerance")?;
    let legacy = !md.has("use_correct_order_on_merge") || md.int("use_correct_order_on_merge")? == 0;
    let (uvo, uvc) = (md.f32n("uv_offset", 2)?, md.f32n("uv_offset_copy", 2)?);
    let rel: Option<(M4, M4)> = match md.deref("mirror_ob", "Object")? {
        Some(mo) => {
            let tmp = mul(&invert(&world(&mo)?).ok_or_else(|| ApiError::new("bad_file", "The matrix of the mirror object cannot be inverted"))?, &world(ob)?);
            Some((tmp, invert(&tmp).ok_or_else(|| ApiError::new("bad_file", "The relative mirror matrix cannot be inverted"))?))
        }
        None => None,
    };
    let mut out = SMesh { pos: sm.pos.clone(), cv: sm.cv.clone(), faces: sm.faces.clone(), uv: sm.uv.clone(), mat: sm.mat.clone(), smooth: sm.smooth.clone(), auto_deg: sm.auto_deg, keys: sm.keys.clone(), notes: sm.notes.clone() };
    let mut origin: Vec<(u32, u8)> = (0..sm.pos.len() as u32).map(|i| (i, 0)).collect();
    for axis in 0..3 {
        if flag & (AXIS_X << axis) == 0 {
            continue;
        }
        let mut s = crate::blend_mesh::ID4;
        s[axis][axis] = -1.0;
        let mtx = match &rel {
            Some((tmp, itmp)) => mul(itmp, &mul(&s, tmp)),
            None => s,
        };
        let m = &out;
        let n = m.pos.len();
        let mut pos = m.pos.clone();
        pos.extend(m.pos.iter().map(|p| apply(&mtx, *p)));
        let mut target: Vec<usize> = (0..2 * n).collect();
        if flag & NO_MERGE == 0 {
            for i in 0..n {
                let (a, b) = (pos[i], pos[n + i]);
                if (0..3).map(|c| (a[c] - b[c]) * (a[c] - b[c])).sum::<f32>() < tol * tol {
                    let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
                    (pos[i], pos[n + i]) = (mid, mid);
                    if legacy { target[i] = n + i } else { target[n + i] = i }
                }
            }
        }
        let keys: Vec<Vec<[f32; 3]>> = m.keys.iter().map(|layer| {
            let mut l = layer.clone();
            l.extend(layer.iter().map(|p| apply(&mtx, *p)));
            for i in 0..n {
                if target[i] != i || target[n + i] != n + i {
                    let (a, b) = (l[i], l[n + i]);
                    let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
                    (l[i], l[n + i]) = (mid, mid);
                }
            }
            (0..2 * n).filter(|i| target[*i] == *i).map(|i| l[i]).collect()
        }).collect();
        let mut remap = vec![u32::MAX; 2 * n];
        let (mut out_pos, mut out_origin) = (Vec::with_capacity(2 * n), Vec::with_capacity(2 * n));
        for i in 0..2 * n {
            if target[i] == i {
                remap[i] = out_pos.len() as u32;
                out_pos.push(pos[i]);
                let (o, f) = origin[i % n];
                let other = if i < n { n + i } else { i - n };
                let now = if flag & VGROUP == 0 { 0 } else if target[other] == i { 2 } else if i >= n { 1 } else { 0 };
                out_origin.push((o, vgroup_mix(f, now)));
            }
        }
        let mut next = SMesh { pos: out_pos, uv: m.uv.as_ref().map(|_| Vec::new()), auto_deg: m.auto_deg, keys, notes: m.notes.clone(), ..SMesh::default() };
        for copy in 0..2 {
            for (f, &(ls, tl)) in m.faces.iter().enumerate() {
                let corners: Vec<usize> = if copy == 0 { (ls as usize..(ls + tl) as usize).collect() } else { std::iter::once(ls as usize).chain((ls as usize + 1..(ls + tl) as usize).rev()).collect() };
                let vs: Vec<usize> = corners.iter().map(|c| m.cv[*c] as usize + copy * n).collect();
                if tl < 3 || vs.iter().all(|v| target[*v] != *v) {
                    continue;
                }
                let start = next.cv.len();
                for (k, v) in vs.iter().enumerate() {
                    let t = remap[target[*v]];
                    if next.cv.len() > start && next.cv.last() == Some(&t) {
                        continue;
                    }
                    next.cv.push(t);
                    if let (Some(o), Some(u)) = (next.uv.as_mut(), m.uv.as_ref()) {
                        o.push(if copy == 0 { u[corners[k]] } else { mirror_uv(u[corners[k]], flag, &uvo, &uvc) });
                    }
                }
                while next.cv.len() > start + 1 && next.cv[start] == next.cv[next.cv.len() - 1] {
                    next.cv.pop();
                    if let Some(o) = next.uv.as_mut() {
                        o.pop();
                    }
                }
                if next.cv.len() - start < 3 {
                    next.cv.truncate(start);
                    if let Some(o) = next.uv.as_mut() {
                        o.truncate(start);
                    }
                    continue;
                }
                next.faces.push((start as u32, (next.cv.len() - start) as u32));
                next.mat.push(m.mat[f]);
                next.smooth.push(m.smooth[f]);
            }
        }
        (out, origin) = (next, out_origin);
    }
    Ok((out, origin))
}
