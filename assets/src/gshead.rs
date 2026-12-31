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
            return Err(format!("高斯点云 {name}:各数组的行数不一样(tri_verts {n} 行,别的 {lens:?})"));
        }
        if !self.sh_high.is_empty() && self.sh_high.len() != n * SH_HIGH * 3 {
            return Err(format!("高斯点云 {name}:sh_high 有 {} 个数,{n} 个高斯应当是 {}", self.sh_high.len(), n * SH_HIGH * 3));
        }
        for (i, t) in self.tri_verts.iter().enumerate() {
            if t.iter().any(|v| *v as usize >= self.verts) {
                return Err(format!("高斯点云 {name}:第 {i} 个高斯的宿主顶点 {t:?} 超出了 verts({})", self.verts));
            }
            if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
                return Err(format!("高斯点云 {name}:第 {i} 个高斯的宿主顶点 {t:?} 有重复的,成不了三角形"));
            }
            if !(self.rest_scale[i] > 1e-6) {
                return Err(format!("高斯点云 {name}:第 {i} 个高斯的 rest_scale 是 {},应当是正的(米)", self.rest_scale[i]));
            }
            if self.local_scale[i].iter().any(|s| !(*s > 0.0)) {
                return Err(format!("高斯点云 {name}:第 {i} 个高斯的 local_scale 是 {:?},三个轴都应当是正的(线性的米,不是对数)", self.local_scale[i]));
            }
            let q = self.local_rot[i];
            if q.iter().map(|x| x * x).sum::<f32>() < 1e-12 {
                return Err(format!("高斯点云 {name}:第 {i} 个高斯的 local_rot 是零四元数"));
            }
            if !(0.0..=1.0).contains(&self.opacity[i]) {
                return Err(format!("高斯点云 {name}:第 {i} 个高斯的 opacity 是 {},应当在 0…1(线性的,不是 logit)", self.opacity[i]));
            }
            match (self.bind_mode[i], self.rest_tri[i]) {
                (0, _) => {}
                (1 | 2, r) if r[0] > 1e-6 && r[2] > 1e-9 => {}
                (1 | 2, r) => return Err(format!("高斯点云 {name}:第 {i} 个高斯是 tri_affine_v1,rest_tri 是 {r:?}:l 和 ey 都要是正的(静止三角形在自己的 [T, B] 里,米)")),
                (m, _) => return Err(format!("高斯点云 {name}:第 {i} 个高斯的 bind_mode 是 {m},引擎认 0(tri_frame_v1)和 1(tri_affine_v1)")),
            }
        }
        if let Some(a) = &self.alt {
            let m = a.index.len();
            if [a.key.len(), a.local_pos.len(), a.local_rot.len(), a.local_scale.len(), a.opacity.len(), a.albedo.len()].iter().any(|l| *l != m) {
                return Err(format!("高斯点云 {name}:第二套参数(alt_*)各数组的行数不一样(alt_index {m} 行)"));
            }
            if a.keys.is_empty() || a.keys.len() > ALT_KEYS || a.keys.iter().any(|c| c.is_empty()) {
                return Err(format!("高斯点云 {name}:第二套参数用了 {} 个通道(头里的 alt_keys),应当是 1…{ALT_KEYS} 个,每个至少一个形态键", a.keys.len()));
            }
            let mut seen = vec![false; n];
            for (r, i) in a.index.iter().enumerate() {
                if *i as usize >= n || std::mem::replace(&mut seen[*i as usize], true) {
                    return Err(format!("高斯点云 {name}:alt_index 第 {r} 行是 {i}:超出了高斯的个数({n})或者重复了"));
                }
                if a.key[r] as usize >= a.keys.len() || a.local_scale[r].iter().any(|s| !(*s > 0.0)) || !(0.0..=1.0).contains(&a.opacity[r]) || a.local_rot[r].iter().map(|x| x * x).sum::<f32>() < 1e-12 {
                    return Err(format!("高斯点云 {name}:第二套参数第 {r} 行不对(alt_key {} 要小于键数 {};大小要是正的;不透明度 0…1;朝向不能是零四元数)", a.key[r], a.keys.len()));
                }
            }
        }
        Ok(())
    }
}
