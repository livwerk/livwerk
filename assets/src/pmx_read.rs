pub struct Vert {
    pub p: [f32; 3],
    pub n: [f32; 3],
    pub uv: [f32; 2],
    pub bones: [i32; 4],
    pub w: [f32; 4],
}

pub struct Mat {
    pub name: String,
    pub diffuse: [f32; 4],
    pub flag: u8,
    pub edge_color: [f32; 4],
    pub edge_size: f32,
    pub tex: i32,
    pub sph: i32,
    pub sph_mode: u8,
    pub toon: i32,
    pub count: usize,
}

pub struct Bone {
    pub name: String,
    pub pos: [f32; 3],
    pub parent: i32,
    pub flags: u16,
    pub append: (i32, f32),
    pub axis: Option<[f32; 3]>,
    pub ik: Option<Ik>,
}

pub struct Ik {
    pub target: i32,
    pub loops: i32,
    pub unit: f32,
    pub links: Vec<(i32, Option<([f32; 3], [f32; 3])>)>,
}

pub struct Morph {
    pub name: String,
    pub offsets: Vec<(u32, [f32; 3])>,
}

pub struct Pmx {
    pub name: String,
    pub comment: String,
    pub verts: Vec<Vert>,
    pub indices: Vec<u32>,
    pub textures: Vec<String>,
    pub mats: Vec<Mat>,
    pub bones: Vec<Bone>,
    pub morphs: Vec<Morph>,
    pub other_morphs: usize,
    pub rigids: Vec<crate::pmx_phys::Rigid>,
    pub joints: Vec<(i32, i32)>,
    pub phys_note: Option<String>,
}

pub(crate) struct R<'a> {
    pub(crate) b: &'a [u8],
    pub(crate) o: usize,
    utf8: bool,
}

impl<'a> R<'a> {
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.o.checked_add(n).filter(|e| *e <= self.b.len()).ok_or_else(|| format!("The PMX ends at byte {} ({} bytes in total)", self.o, self.b.len()))?;
        let s = &self.b[self.o..end];
        self.o = end;
        Ok(s)
    }
    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    pub(crate) fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub(crate) fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub(crate) fn fs<const N: usize>(&mut self) -> Result<[f32; N], String> {
        let mut a = [0f32; N];
        for x in a.iter_mut() {
            *x = self.f32()?;
        }
        Ok(a)
    }
    pub(crate) fn len(&mut self) -> Result<usize, String> {
        usize::try_from(self.i32()?).map_err(|_| "The PMX has a negative count".to_string())
    }
    pub(crate) fn str(&mut self) -> Result<String, String> {
        let n = self.len()?;
        let utf8 = self.utf8;
        let s = self.take(n)?;
        Ok(if utf8 { String::from_utf8_lossy(s).into_owned() } else { String::from_utf16_lossy(&s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) })
    }
    pub(crate) fn idx(&mut self, size: u8, unsigned: bool) -> Result<i32, String> {
        Ok(match (size, unsigned) {
            (1, true) => self.u8()? as i32,
            (1, false) => self.u8()? as i8 as i32,
            (2, true) => u16::from_le_bytes(self.take(2)?.try_into().unwrap()) as i32,
            (2, false) => i16::from_le_bytes(self.take(2)?.try_into().unwrap()) as i32,
            _ => self.i32()?,
        })
    }
}

pub fn is_pmx(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PMX ")
}

pub fn read(bytes: &[u8]) -> Result<Pmx, String> {
    if !is_pmx(bytes) {
        return Err("Not a PMX file (it does not start with \"PMX \")".into());
    }
    let mut r = R { b: bytes, o: 4, utf8: false };
    let ver = r.f32()?;
    let n = r.u8()? as usize;
    let g = r.take(n)?.to_vec();
    if n < 8 {
        return Err(format!("The PMX header has {n} globals, needs at least 8"));
    }
    let (add_uv, vi, ti, mi, bi, moi, ri) = (g[1] as usize, g[2], g[3], g[4], g[5], g[6], g[7]);
    r.utf8 = g[0] == 1;
    let name = r.str()?;
    r.str()?;
    let comment = r.str()?;
    r.str()?;
    let nv = r.len()?;
    let mut verts = Vec::with_capacity(nv.min(1 << 22));
    for _ in 0..nv {
        let (p, nrm, uv) = (r.fs::<3>()?, r.fs::<3>()?, r.fs::<2>()?);
        r.take(16 * add_uv)?;
        let kind = r.u8()?;
        let (mut bones, mut w) = ([-1i32; 4], [0f32; 4]);
        match kind {
            0 => (bones[0], w[0]) = (r.idx(bi, false)?, 1.0),
            1 | 3 => {
                (bones[0], bones[1]) = (r.idx(bi, false)?, r.idx(bi, false)?);
                w[0] = r.f32()?;
                w[1] = 1.0 - w[0];
                if kind == 3 {
                    r.take(36)?;
                }
            }
            2 | 4 => {
                for b in bones.iter_mut() {
                    *b = r.idx(bi, false)?;
                }
                w = r.fs::<4>()?;
            }
            k => return Err(format!("Unknown PMX skinning type {k}")),
        }
        r.f32()?;
        verts.push(Vert { p, n: nrm, uv, bones, w });
    }
    let nf = r.len()?;
    let mut indices = Vec::with_capacity(nf.min(1 << 24));
    for _ in 0..nf {
        indices.push(r.idx(vi, true)? as u32);
    }
    let nt = r.len()?;
    let textures = (0..nt).map(|_| r.str()).collect::<Result<Vec<_>, _>>()?;
    let nm = r.len()?;
    let mut mats = Vec::with_capacity(nm.min(4096));
    for _ in 0..nm {
        let name = r.str()?;
        r.str()?;
        let diffuse = r.fs::<4>()?;
        r.take(12 + 4 + 12)?;
        let flag = r.u8()?;
        let edge_color = r.fs::<4>()?;
        let edge_size = r.f32()?;
        let (tex, sph) = (r.idx(ti, false)?, r.idx(ti, false)?);
        let sph_mode = r.u8()?;
        let toon = if r.u8()? == 1 { -2 - r.u8()? as i32 } else { r.idx(ti, false)? };
        r.str()?;
        let count = r.len()?;
        mats.push(Mat { name, diffuse, flag, edge_color, edge_size, tex, sph, sph_mode, toon, count });
    }
    let nb = r.len()?;
    let mut bones = Vec::with_capacity(nb.min(1 << 16));
    for _ in 0..nb {
        let name = r.str()?;
        r.str()?;
        let pos = r.fs::<3>()?;
        let parent = r.idx(bi, false)?;
        r.i32()?;
        let flags = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
        if flags & 1 != 0 {
            r.idx(bi, false)?;
        } else {
            r.take(12)?;
        }
        let append = if flags & 0x300 != 0 { (r.idx(bi, false)?, r.f32()?) } else { (-1, 0.0) };
        let axis = if flags & 0x400 != 0 { Some(r.fs::<3>()?) } else { None };
        if flags & 0x800 != 0 {
            r.take(24)?;
        }
        if flags & 0x2000 != 0 {
            r.i32()?;
        }
        let mut ik = None;
        if flags & 0x20 != 0 {
            let (target, loops, unit) = (r.idx(bi, false)?, r.i32()?, r.f32()?);
            let mut links = Vec::new();
            for _ in 0..r.len()? {
                let bone = r.idx(bi, false)?;
                let limit = if r.u8()? == 1 { Some((r.fs::<3>()?, r.fs::<3>()?)) } else { None };
                links.push((bone, limit));
            }
            ik = Some(Ik { target, loops, unit, links });
        }
        bones.push(Bone { name, pos, parent, flags, append, axis, ik });
    }
    let nmo = r.len()?;
    let (mut morphs, mut other_morphs) = (Vec::new(), 0);
    for _ in 0..nmo {
        let name = r.str()?;
        r.str()?;
        r.u8()?;
        let kind = r.u8()?;
        let c = r.len()?;
        let mut offsets = Vec::new();
        for _ in 0..c {
            match kind {
                0 | 9 => {
                    r.idx(moi, false)?;
                    r.f32()?;
                }
                1 => offsets.push((r.idx(vi, true)? as u32, r.fs::<3>()?)),
                2 => {
                    r.idx(bi, false)?;
                    r.take(28)?;
                }
                3..=7 => {
                    r.idx(vi, true)?;
                    r.take(16)?;
                }
                8 => {
                    r.idx(mi, false)?;
                    r.take(1 + 16 + 12 + 4 + 12 + 16 + 4 + 16 + 16 + 16)?;
                }
                10 => {
                    r.idx(ri, false)?;
                    r.take(25)?;
                }
                k => return Err(format!("PMX shape key {name} has unknown type {k} (file version {ver})")),
            }
        }
        if kind == 1 {
            morphs.push(Morph { name, offsets });
        } else {
            other_morphs += 1;
        }
    }
    let (rigids, joints, phys_note) = match crate::pmx_phys::read(&mut r, bi, moi, ri) {
        Ok((a, b)) => (a, b, None),
        Err(e) => (Vec::new(), Vec::new(), Some(e)),
    };
    Ok(Pmx { name, comment, verts, indices, textures, mats, bones, morphs, other_morphs, rigids, joints, phys_note })
}
