use crate::stage::{Mat, Obj, Stage, Tex};
use engine_api::ApiError;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::sync::Arc;

fn textured(m: &Mat) -> bool {
    m.base_tex.is_some() || m.normal_tex.is_some() || m.data_tex.is_some() || m.emit_tex.is_some() || (m.ao_tex.is_some() && !m.ao_uv2)
}

pub(crate) fn overlaps(m: &Mesh, keep: &dyn Fn(usize) -> bool) -> bool {
    const N: usize = 512;
    let mut owner = vec![u32::MAX; N * N];
    let (mut twice, mut all) = (0usize, 0usize);
    for t in (0..m.nt()).filter(|t| keep(*t)) {
        let p = m.tri(t).map(|v| m.uv[v]);
        if p.iter().flatten().any(|x| !(-1e-4..=1.0001).contains(x)) {
            return true;
        }
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area.abs() < 1e-12 {
            if len(m.face_normal(t)) > 1e-12 {
                twice += 1;
                all += 1;
            }
            continue;
        }
        let q = p.map(|u| u.map(|x| x * N as f32));
        let r = |k: usize| (q.iter().map(|c| c[k]).fold(f32::MAX, f32::min).floor().max(0.0) as usize, (q.iter().map(|c| c[k]).fold(0f32, f32::max).ceil() as usize).min(N));
        let ((x0, x1), (y0, y1)) = (r(0), r(1));
        for y in y0..y1 {
            for x in x0..x1 {
                let c = [x as f32 + 0.5, y as f32 + 0.5];
                let e = |a: V2, b: V2| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * area.signum();
                if e(q[0], q[1]) > 0.0 && e(q[1], q[2]) > 0.0 && e(q[2], q[0]) > 0.0 {
                    all += 1;
                    let o = &mut owner[y * N + x];
                    twice += (*o != u32::MAX) as usize;
                    *o = t as u32;
                }
            }
        }
    }
    twice * 50 > all.max(1)
}

fn mean(t: &Tex) -> V3 {
    let lut = crate::color::lut();
    let step = (t.px.len() / 4 / 4096).max(1);
    let (mut s, mut n) = ([0f32; 3], 0f32);
    for p in t.px.chunks_exact(4).step_by(step) {
        let c = [p[0], p[1], p[2]].map(|x| if t.srgb { lut[x as usize] } else { x as f32 / 255.0 });
        s = add(s, c);
        n += 1.0;
    }
    mul(s, 1.0 / n.max(1.0)).map(|x| x.max(0.004))
}

fn unique(st: &Stage, want: String) -> String {
    let mut n = want.clone();
    let mut k = 1;
    while st.mats.contains_key(&n) {
        k += 1;
        n = format!("{want}.{k}");
    }
    n
}

fn by_vertex(st: &mut Stage, id: &str, ob: &mut Obj, mi: usize, world: &Mesh) {
    let mn = ob.mesh.mats[mi].clone();
    let mt = st.mat(&mn);
    let avg = mt.base_tex.as_ref().and_then(|t| st.texs.get(t)).map_or([1.0; 3], |t| mean(t));
    let layers = mt.layers();
    let mut hot = vec![false; ob.mesh.nv()];
    (0..ob.mesh.nt()).filter(|t| ob.mesh.tri_mat[*t] as usize == mi).for_each(|t| ob.mesh.tri(t).iter().for_each(|v| hot[*v] = true));
    let col: Vec<Option<V3>> = crate::par::rows(ob.mesh.nv().div_ceil(4096) as u32, &|r| {
        (r as usize * 4096..((r as usize + 1) * 4096).min(hot.len())).map(|v| hot[v].then(|| {
            let mut c = [mt.base[0], mt.base[1], mt.base[2]];
            for l in &layers {
                let k = l.at_n(world.pos[v], world.nrm[v]) * l.mix;
                c = [0, 1, 2].map(|i| c[i] + (l.color[i] / avg[i] - c[i]) * k);
            }
            c
        })).collect::<Vec<_>>()
    }).into_iter().flatten().collect();
    let peak = col.iter().flatten().fold([1e-4f32; 3], |m, c| vmax(m, *c));
    for (v, c) in col.iter().enumerate() {
        if let Some(c) = c {
            let old = ob.mesh.col[v];
            ob.mesh.col[v] = [0, 1, 2, 3].map(|k| if k == 3 { old[3] } else { ((c[k] / peak[k]).clamp(0.0, 1.0) * old[k] as f32 + 0.5) as u8 });
        }
    }
    let mut m2 = mt.clone();
    m2.params.retain(|k, _| !k.starts_with("pat"));
    m2.base = [peak[0], peak[1], peak[2], mt.base[3]];
    let new = unique(st, format!("{id}.{mn}"));
    st.mats.insert(new.clone(), m2);
    ob.mesh.mats[mi] = new;
}

fn by_texture(st: &mut Stage, id: &str, ob: &mut Obj, mi: usize, world: &Mesh, size: u32) {
    let mn = ob.mesh.mats[mi].clone();
    let mt = st.mat(&mn);
    let tex = |t: &Option<String>| t.as_ref().and_then(|t| st.texs.get(t)).cloned();
    let (bt, et) = (tex(&mt.base_tex), tex(&mt.emit_tex));
    let (base, emit, mr) = crate::bake2::pattern(&ob.mesh, world, mi as u16, &mt, bt.as_deref(), et.as_deref(), size, 6);
    let new = unique(st, format!("{id}.{mn}"));
    let mut m2 = mt.clone();
    m2.params.retain(|k, _| !k.starts_with("pat"));
    if let Some(d) = mr {
        st.texs.insert(format!("{new}.data"), Arc::new(d));
        m2.data_tex = Some(format!("{new}.data"));
        m2.put("surf.rough_map", 1.0);
        m2.put("surf.metal", 1.0);
    }
    m2.base = [1.0, 1.0, 1.0, mt.base[3]];
    st.texs.insert(format!("{new}.base"), Arc::new(base));
    m2.base_tex = Some(format!("{new}.base"));
    if let Some((e, peak)) = emit {
        st.texs.insert(format!("{new}.emit"), Arc::new(e));
        m2.emit_tex = Some(format!("{new}.emit"));
        let _ = m2.set("surf.emit_rgb", &[peak; 3]);
    }
    st.mats.insert(new.clone(), m2);
    ob.mesh.mats[mi] = new;
}

pub fn prepare(st: &Stage, ids: &[String], want: u32) -> Result<(Option<Stage>, Vec<String>), ApiError> {
    let patterned = |id: &String| -> Vec<usize> {
        st.objs[id].mesh.mats.iter().enumerate().filter(|(_, m)| !st.mat(m).layers().is_empty()).map(|(i, _)| i).collect()
    };
    if ids.iter().all(|i| patterned(i).is_empty()) {
        return Ok((None, Vec::new()));
    }
    let mut out = Stage { mats: st.mats.clone(), texs: st.texs.clone(), rigs: st.rigs.clone(), clips: st.clips.clone(), clouds: st.clouds.clone(), phys: st.phys.clone(), notes: st.notes.clone(), gear: st.gear.clone(), ..Stage::default() };
    let mut warn = Vec::new();
    for id in ids {
        let mut ob = st.obj(id)?.clone();
        let mis = patterned(id);
        if mis.is_empty() {
            out.objs.insert(id.clone(), ob);
            continue;
        }
        let place = ob.places()[0];
        let mut world = ob.mesh.clone();
        world.transform(place);
        let on = |m: &Mesh, t: usize| mis.contains(&(m.tri_mat[t] as usize));
        let (mut area, mut n) = (0f64, 0usize);
        (0..world.nt()).filter(|t| on(&world, *t)).for_each(|t| { area += len(world.face_normal(t)) as f64 * 0.5; n += 1 });
        let scale = mis.iter().flat_map(|i| st.mat(&ob.mesh.mats[*i]).layers()).filter(|l| l.kind < 4).map(|l| l.scale).fold(0.1f32, f32::max);
        let edge = (area / n.max(1) as f64 * 2.3).sqrt() as f32;
        let any_tex = ob.mesh.mats.iter().any(|m| textured(&st.mat(m)));
        let own_uv = !overlaps(&ob.mesh, &|t| on(&ob.mesh, t));
        let glow = mis.iter().any(|i| st.mat(&ob.mesh.mats[*i]).layers().iter().any(|l| l.emit > 0.0));
        let dense = edge * scale < 0.12 && !glow;
        if (any_tex && !own_uv) || dense {
            if mis.iter().any(|i| st.mat(&ob.mesh.mats[*i]).layers().iter().any(|l| l.rough >= 0.0 || l.metal >= 0.0)) {
                warn.push(format!("{id}:花纹烘进了顶点色,花纹里改的粗糙 / 金属没带上"));
            }
            if !dense && edge * scale > 0.5 {
                warn.push(format!("{id}:底色贴图是平铺的,花纹只能烘进顶点色,而网格比花纹稀(边长约 {edge:.2} 米),会糊:mesh.subdivide {{smooth: false}} 加密,或 bake.layers 烘成独有的贴图"));
            }
            mis.iter().for_each(|mi| by_vertex(&mut out, id, &mut ob, *mi, &world));
        } else {
            let size = if want > 0 { want.clamp(64, 8192) } else { ((area.sqrt() as f32 * 1.3 * scale * 12.0) as u32).clamp(256, 4096).next_power_of_two().min(4096) };
            if !own_uv {
                ob.mesh = crate::fastuv::atlas(&ob.mesh, true, size, 6, 75.0).mesh;
                world = ob.mesh.clone();
                world.transform(place);
            }
            mis.iter().for_each(|mi| by_texture(&mut out, id, &mut ob, *mi, &world, size));
        }
        out.objs.insert(id.clone(), ob);
    }
    Ok((Some(out), warn))
}
