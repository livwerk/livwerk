#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shading {
    Pbr,
    Baked,
}

impl Shading {
    pub fn name(self) -> &'static str {
        match self {
            Shading::Pbr => "relightable_pbr_v1",
            Shading::Baked => "baked_rgb_v1",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct GsAlt {
    pub keys: Vec<Vec<(String, f32)>>,
    pub index: Vec<u32>,
    pub key: Vec<u8>,
    pub local_pos: Vec<[f32; 3]>,
    pub local_rot: Vec<[f32; 4]>,
    pub local_scale: Vec<[f32; 3]>,
    pub opacity: Vec<f32>,
    pub albedo: Vec<[f32; 3]>,
}

pub const ALT_KEYS: usize = 8;
pub const SH_HIGH: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub struct GsHead {
    pub name: String,
    pub topo: String,
    pub verts: usize,
    pub shading: Shading,
    pub hide_mats: Vec<String>,
    pub tri_verts: Vec<[u32; 3]>,
    pub rest_scale: Vec<f32>,
    pub local_pos: Vec<[f32; 3]>,
    pub local_rot: Vec<[f32; 4]>,
    pub local_scale: Vec<[f32; 3]>,
    pub opacity: Vec<f32>,
    pub albedo: Vec<[f32; 3]>,
    pub local_normal: Vec<[f32; 3]>,
    pub local_tangent: Vec<[f32; 3]>,
    pub pbr: Vec<[f32; 4]>,
    pub kind: Vec<u8>,
    pub sh_res: Vec<[f32; 3]>,
    pub sh1: Vec<[f32; 9]>,
    pub sh_high: Vec<f32>,
    pub alt: Option<GsAlt>,
    pub bind_mode: Vec<u8>,
    pub rest_tri: Vec<[f32; 3]>,
    pub mesh_host: bool,
    pub flags: Vec<u8>,
}


impl GsHead {
    pub fn count(&self) -> usize {
        self.tri_verts.len()
    }

    pub fn check(&self) -> Result<(), String> {
        let (n, name) = (self.count(), &self.name);
        let lens = [self.rest_scale.len(), self.local_pos.len(), self.local_rot.len(), self.local_scale.len(), self.opacity.len(), self.albedo.len(), self.local_normal.len(), self.local_tangent.len(), self.pbr.len(), self.kind.len(), self.sh_res.len(), self.sh1.len(), self.bind_mode.len(), self.rest_tri.len(), self.flags.len()];
        if lens.iter().any(|l| *l != n) {
            return Err(format!("Splat cloud {name}: arrays differ in rows (tri_verts {n}, others {lens:?})"));
        }
        if !self.sh_high.is_empty() && self.sh_high.len() != n * SH_HIGH * 3 {
            return Err(format!("Splat cloud {name}: sh_high has {} numbers, but {n} splats need {}", self.sh_high.len(), n * SH_HIGH * 3));
        }
        for (i, t) in self.tri_verts.iter().enumerate() {
            if t.iter().any(|v| *v as usize >= self.verts) {
                return Err(format!("Splat cloud {name}: splat {i} rides on vertices {t:?}, beyond verts ({})", self.verts));
            }
            if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
                return Err(format!("Splat cloud {name}: splat {i} rides on vertices {t:?}, which repeat and form no triangle"));
            }
            if !(self.rest_scale[i] > 1e-6) {
                return Err(format!("Splat cloud {name}: splat {i} has rest_scale {}, which must be positive (meters)", self.rest_scale[i]));
            }
            if self.local_scale[i].iter().any(|s| !(*s > 0.0)) {
                return Err(format!("Splat cloud {name}: splat {i} has local_scale {:?}; all three must be positive (linear meters, not logarithms)", self.local_scale[i]));
            }
            let q = self.local_rot[i];
            if q.iter().map(|x| x * x).sum::<f32>() < 1e-12 {
                return Err(format!("Splat cloud {name}: splat {i} has a zero quaternion as local_rot"));
            }
            if !(0.0..=1.0).contains(&self.opacity[i]) {
                return Err(format!("Splat cloud {name}: splat {i} has opacity {}, which must be 0…1 (linear, not logit)", self.opacity[i]));
            }
            match (self.bind_mode[i], self.rest_tri[i]) {
                (0, _) => {}
                (1 | 2, r) if r[0] > 1e-6 && r[2] > 1e-9 => {}
                (1 | 2, r) => return Err(format!("Splat cloud {name}: splat {i} is tri_affine_v1 with rest_tri {r:?}: l and ey must be positive (the rest triangle in its own [T, B], meters)")),
                (m, _) => return Err(format!("Splat cloud {name}: splat {i} has bind_mode {m}; only 0 (tri_frame_v1) and 1 (tri_affine_v1) are supported")),
            }
        }
        if let Some(a) = &self.alt {
            let m = a.index.len();
            if [a.key.len(), a.local_pos.len(), a.local_rot.len(), a.local_scale.len(), a.opacity.len(), a.albedo.len()].iter().any(|l| *l != m) {
                return Err(format!("Splat cloud {name}: the second set (alt_*) has arrays of different lengths (alt_index {m} rows)"));
            }
            if a.keys.is_empty() || a.keys.len() > ALT_KEYS || a.keys.iter().any(|c| c.is_empty()) {
                return Err(format!("Splat cloud {name}: the second set uses {} channels (alt_keys in the header); it must be 1…{ALT_KEYS}, each with at least one shape key", a.keys.len()));
            }
            let mut seen = vec![false; n];
            for (r, i) in a.index.iter().enumerate() {
                if *i as usize >= n || std::mem::replace(&mut seen[*i as usize], true) {
                    return Err(format!("Splat cloud {name}: alt_index row {r} is {i}: beyond the number of splats ({n}) or repeated"));
                }
                if a.key[r] as usize >= a.keys.len() || a.local_scale[r].iter().any(|s| !(*s > 0.0)) || !(0.0..=1.0).contains(&a.opacity[r]) || a.local_rot[r].iter().map(|x| x * x).sum::<f32>() < 1e-12 {
                    return Err(format!("Splat cloud {name}: row {r} of the second set is invalid (alt_key {} must be less than the {} keys; sizes positive; opacity 0…1; rotation not zero)", a.key[r], a.keys.len()));
                }
            }
        }
        Ok(())
    }
}
