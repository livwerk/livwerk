use crate::blend::{Blend, Struct, View};
use crate::blend_attr::{self as attr, CORNER, FACE, POINT};
use crate::cmd_blend::layers;
use engine_api::ApiError;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

#[derive(Default)]
pub struct SMesh {
    pub pos: Vec<[f32; 3]>,
    pub cv: Vec<u32>,
    pub faces: Vec<(u32, u32)>,
    pub uv: Option<Vec<[f32; 2]>>,
    pub mat: Vec<u16>,
    pub smooth: Vec<bool>,
    pub auto_deg: Option<f32>,
    pub keys: Vec<Vec<[f32; 3]>>,
    pub notes: Vec<String>,
}

type Layer<'a> = (String, i64, View<'a>, usize);

fn rows<'a>(b: &'a Blend, addr: u64, ty: &str) -> Result<Option<(usize, usize, usize, &'a Struct)>, ApiError> {
    let Some(blk) = b.block_at(addr) else { return Ok(None) };
    let st = &b.dna.structs[b.dna.find(ty).ok_or_else(|| bad(format!("This version has no structure {ty}")))?];
    let step = st.size.max(1);
    Ok(Some((blk.start, step, blk.len / step, st)))
}

fn off(st: &Struct, name: &str, ty: &str) -> Result<usize, ApiError> {
    st.field(name).map(|f| f.off).ok_or_else(|| bad(format!("{ty} has no field {name}")))
}

fn u32_in(b: &Blend, d: &[u8], at: usize) -> u32 {
    let a = [d[at], d[at + 1], d[at + 2], d[at + 3]];
    if b.le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }
}

fn render<'a, 'b>(ls: &'b [&'b Layer<'a>]) -> Option<&'b Layer<'a>> {
    let k = ls.first()?.2.int("active_rnd").ok()?.max(0) as usize;
    ls.get(k.min(ls.len() - 1)).copied()
}

pub fn read(me: &View) -> Result<SMesh, ApiError> {
    let b = me.b;
    let [nv, _, nf, nl] = attr::counts(me)?;
    let attrs = attr::all(me)?;
    let cd = |names: &[&'static str]| match me.pick(names) {
        Some(n) => layers(&me.sub(n)?),
        None => Ok(Vec::new()),
    };
    let (vl, pl, ll) = (cd(&["vdata", "vert_data"])?, cd(&["pdata", "face_data"])?, cd(&["ldata", "corner_data"])?);
    let old_ptr = |layer: Option<&Layer<'_>>, field: &'static str| -> Result<u64, ApiError> {
        match layer {
            Some(l) => l.2.ptr("data"),
            None if me.has(field) => me.ptr(field),
            None => Ok(0),
        }
    };
    let mut out = SMesh::default();
    if let Some(a) = attr::find(&attrs, POINT, "position", attr::FLOAT3) {
        out.pos = (0..nv).map(|i| a.f32s::<3>(i)).collect();
    } else if nv > 0 {
        let (at, step, n, st) = rows(b, old_ptr(vl.iter().find(|l| l.1 == 0), "mvert")?, "MVert")?.ok_or_else(|| bad("The mesh has no vertex data (neither a position layer nor MVert)"))?;
        let co = off(st, "co", "MVert")?;
        if n < nv {
            return Err(bad("MVert is shorter than the vertex count"));
        }
        out.pos = (0..nv).map(|i| -> Result<[f32; 3], ApiError> { let p = at + i * step + co; Ok([b.f32_at(p)?, b.f32_at(p + 4)?, b.f32_at(p + 8)?]) }).collect::<Result<_, ApiError>>()?;
    }
    if let Some(a) = attr::find(&attrs, CORNER, ".corner_vert", attr::INT32) {
        out.cv = (0..nl).map(|i| a.u32(i)).collect();
    } else if nl > 0 {
        let (at, step, n, st) = rows(b, old_ptr(ll.iter().find(|l| l.1 == 26), "mloop")?, "MLoop")?.ok_or_else(|| bad("The mesh has no corner vertices (neither .corner_vert nor MLoop)"))?;
        let v = off(st, "v", "MLoop")?;
        if n < nl {
            return Err(bad("MLoop is shorter than the corner count"));
        }
        out.cv = (0..nl).map(|i| b.u32_at(at + i * step + v)).collect::<Result<_, ApiError>>()?;
    }
    if out.cv.iter().any(|v| *v as usize >= nv) {
        return Err(bad("Corner vertex out of range"));
    }
    let offs = me.pick(&["poly_offset_indices", "face_offset_indices"]).map(|n| me.ptr(n)).transpose()?.filter(|p| *p != 0);
    out.mat = vec![0; nf];
    out.smooth = vec![true; nf];
    if let Some(p) = offs {
        let d = b.bytes_at(p).filter(|d| d.len() >= (nf + 1) * 4).ok_or_else(|| bad("The face offsets are shorter than the face count"))?;
        out.faces = (0..nf).map(|f| { let (s, e) = (u32_in(b, d, 4 * f), u32_in(b, d, 4 * f + 4)); (s, e.saturating_sub(s)) }).collect();
    } else if nf > 0 {
        let (at, step, n, st) = rows(b, old_ptr(pl.iter().find(|l| l.1 == 25), "mpoly")?, "MPoly")?.ok_or_else(|| bad("The mesh has no face data (neither offsets nor MPoly)"))?;
        let (ls, tl) = (off(st, "loopstart", "MPoly")?, off(st, "totloop", "MPoly")?);
        if n < nf {
            return Err(bad("MPoly is shorter than the face count"));
        }
        out.faces = (0..nf).map(|f| -> Result<(u32, u32), ApiError> { Ok((b.u32_at(at + f * step + ls)?, b.u32_at(at + f * step + tl)?)) }).collect::<Result<_, ApiError>>()?;
        if let Some(mf) = st.field("mat_nr") {
            out.mat = (0..nf).map(|f| b.u16_at(at + f * step + mf.off).map(|x| (x as i16).max(0) as u16)).collect::<Result<_, ApiError>>()?;
        }
        if let Some(ff) = st.field("flag") {
            out.smooth = (0..nf).map(|f| b.data.get(at + f * step + ff.off).is_some_and(|x| x & 1 != 0)).collect();
        }
    }
    if out.faces.iter().any(|(s, n)| (*s as usize).checked_add(*n as usize).map_or(true, |e| e > nl)) {
        return Err(bad("Face corner out of range"));
    }
    if let Some(a) = attr::find(&attrs, FACE, "material_index", attr::INT32) {
        out.mat = (0..nf).map(|f| (a.u32(f) as i32).clamp(0, u16::MAX as i32) as u16).collect();
    }
    if let Some(a) = attr::find(&attrs, FACE, "sharp_face", attr::BOOL) {
        out.smooth = (0..nf).map(|f| a.byte(f) == 0).collect();
    }
    let old_uv: Vec<&Layer<'_>> = ll.iter().filter(|l| l.1 == 16).collect();
    if let Some(a) = attr::uv(me, &attrs, true)? {
        out.uv = Some((0..nl).map(|i| a.f32s::<2>(i)).collect());
    } else if let Some(l) = render(&old_uv) {
        if let Some((at, step, n, st)) = rows(b, l.2.ptr("data")?, "MLoopUV")? {
            let uv = off(st, "uv", "MLoopUV")?;
            if n < nl {
                return Err(bad("MLoopUV is shorter than the corner count"));
            }
            out.uv = Some((0..nl).map(|i| -> Result<[f32; 2], ApiError> { let p = at + i * step + uv; Ok([b.f32_at(p)?, b.f32_at(p + 4)?]) }).collect::<Result<_, ApiError>>()?);
        }
    }
    if me.has("smoothresh") && me.has("flag") && me.int("flag")? & (1 << 5) != 0 {
        out.auto_deg = Some(me.f32("smoothresh")?.to_degrees().clamp(0.0, 180.0));
    }
    if ll.iter().any(|l| l.1 == 41) || attr::find(&attrs, CORNER, "custom_normal", attr::INT16_2D).is_some() {
        out.notes.push("custom normals ignored (recomputed from smoothing and angle)".into());
    }
    if attr::find(&attrs, attr::EDGE, "sharp_edge", attr::BOOL).is_some() {
        out.notes.push("sharp edge marks ignored (normals recomputed from smoothing and angle)".into());
    }
    Ok(out)
}
