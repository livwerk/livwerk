use engine_api::{ApiError, Ctx};
use engine_core_mesh::v::{V3, vmax, vmin};
use engine_core_mesh::{Mesh, Xf};
use crate::shelf::{Log, Shelf};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Obj {
    pub mesh: Mesh,
    pub xf: Xf,
    pub rig: Option<String>,
    pub follow: Option<(String, String)>,
    pub lod: Option<String>,
    pub inst: Vec<Xf>,
    pub proto: Option<String>,
}

impl Obj {
    pub fn new(mesh: Mesh) -> Obj {
        Obj { mesh, xf: Xf::ID, rig: None, follow: None, lod: None, inst: Vec::new(), proto: None }
    }

    pub fn copies(&self) -> usize {
        self.inst.len().max(1)
    }

    pub fn places(&self) -> Vec<Xf> {
        if self.inst.is_empty() { vec![self.xf] } else { self.inst.iter().map(|i| self.xf.mul(*i)).collect() }
    }

    pub fn whole(&self) -> Mesh {
        let mut m = Mesh::new();
        self.places().into_iter().for_each(|x| m.append(&self.mesh, x));
        m
    }

    pub fn bounds(&self) -> (V3, V3) {
        let (lo, hi) = self.mesh.bounds();
        let mut out: Option<(V3, V3)> = None;
        for x in self.places() {
            let (l, h) = if x == Xf::ID {
                (lo, hi)
            } else if self.inst.is_empty() && self.mesh.nv() > 0 {
                let first = x.point(self.mesh.pos[0]);
                self.mesh.pos.iter().map(|p| x.point(*p)).fold((first, first), |(l, h), p| (vmin(l, p), vmax(h, p)))
            } else {
                let c = |k: usize| x.point([0, 1, 2].map(|a| if k >> a & 1 == 0 { lo[a] } else { hi[a] }));
                (1..8).fold((c(0), c(0)), |(l, h), k| (vmin(l, c(k)), vmax(h, c(k))))
            };
            out = Some(out.map_or((l, h), |(a, b)| (vmin(a, l), vmax(b, h))));
        }
        out.unwrap_or(([0.0; 3], [0.0; 3]))
    }

    pub fn realize(&mut self) {
        if !self.inst.is_empty() {
            self.mesh = self.whole();
            self.xf = Xf::ID;
            self.inst.clear();
            self.proto = None;
        }
    }
}

pub use engine_core_trace::mat::Alpha;
pub use engine_core_trace::tex::Tex;

#[derive(Clone, Debug)]
pub struct Mat {
    pub kind: String,
    pub base: [f32; 4],
    pub base_tex: Option<String>,
    pub normal_tex: Option<String>,
    pub data_tex: Option<String>,
    pub emit_tex: Option<String>,
    pub ao_tex: Option<String>,
    pub ao_uv2: bool,
    pub alpha: Alpha,
    pub two_sided: bool,
    pub params: BTreeMap<String, Vec<f32>>,
    pub recipe: Option<String>,
}

impl Default for Mat {
    fn default() -> Mat {
        Mat { kind: "generic".into(), base: [0.8, 0.8, 0.8, 1.0], base_tex: None, normal_tex: None, data_tex: None, emit_tex: None, ao_tex: None, ao_uv2: false, alpha: Alpha::Opaque, two_sided: false, params: BTreeMap::new(), recipe: None }
    }
}

impl Mat {
    pub fn resolved(&self) -> crate::material::MaterialParams {
        let own: Vec<(String, Vec<f32>)> = self.params.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        crate::material::resolve(&self.kind, self.alpha == Alpha::Blend, &[], &own)
    }

    pub fn get(&self, name: &str) -> Vec<f32> {
        if let Some(v) = self.params.get(name) {
            return v.clone();
        }
        crate::material::get(&self.resolved(), name).unwrap_or_default()
    }

    pub fn num(&self, name: &str) -> f32 {
        self.get(name).first().copied().unwrap_or(0.0)
    }

    pub fn rgb(&self, name: &str) -> [f32; 3] {
        let v = self.get(name);
        if v.len() >= 3 { [v[0], v[1], v[2]] } else { [0.0; 3] }
    }

    pub fn set(&mut self, name: &str, v: &[f32]) -> Result<(), String> {
        let def = &crate::material::style().def;
        let p = def.find(name).ok_or_else(|| format!("Unknown standard lighting (std3d) parameter {name}"))?;
        let n = if p.kind == crate::material::Kind::Color { 3 } else { 1 };
        if v.len() != n || v.iter().any(|x| !x.is_finite()) {
            return Err(format!("{name} requires {}", if n == 3 { "three finite numbers [r, g, b]" } else { "a finite number" }));
        }
        self.params.insert(name.to_string(), v.iter().map(|x| x.clamp(p.min, p.max)).collect());
        Ok(())
    }

    pub fn put(&mut self, name: &str, x: f32) {
        let _ = self.set(name, &[x]);
    }

    pub fn trace(&self, name: &str, tex: &mut dyn FnMut(&Option<String>) -> Option<u32>) -> engine_core_trace::Mat {
        let p = self.resolved();
        let m = engine_core_trace::Mat { name: name.to_string(), kind: self.kind.clone(), base: self.base, base_tex: tex(&self.base_tex), normal_tex: tex(&self.normal_tex), data_tex: tex(&self.data_tex), emit_tex: tex(&self.emit_tex), alpha: self.alpha, two_sided: self.two_sided, ..Default::default() };
        let mut m = m.with_params(&|n| crate::material::get(&p, n));
        if self.kind == "hair" && crate::studio::on() {
            (m.fiber, m.thin) = (true, 0.4);
        }
        m
    }

    pub fn layers(&self) -> Vec<engine_core_trace::Layer> {
        self.trace("", &mut |_| None).layers
    }
}

#[derive(Default, Clone)]
pub struct Stage {
    pub objs: Shelf<Obj>,
    pub mats: Shelf<Mat>,
    pub texs: Shelf<std::sync::Arc<Tex>>,
    pub tiles: Shelf<[f32; 2]>,
    pub rigs: Shelf<crate::rig::Rig>,
    pub clips: Shelf<crate::clip::Clip>,
    pub bodies: BTreeMap<String, engine_api::Value>,
    pub refs: BTreeMap<String, crate::cmd_ref::Ref>,
    pub looks: Vec<(std::sync::Arc<engine_core_trace::Setup>, Option<crate::photo::View>)>,
    pub photos: BTreeMap<String, std::sync::Arc<crate::photo::Photo>>,
    pub motions: BTreeMap<String, std::sync::Arc<crate::motion::Motion>>,
    pub plumes: Vec<std::sync::Arc<crate::plume::Plume>>,
    pub pools: BTreeMap<String, std::sync::Arc<dyn crate::pool::Water>>,
    pub sprays: BTreeMap<String, std::sync::Arc<dyn crate::pour::Flowing>>,
    pub wets: BTreeMap<String, std::sync::Arc<crate::pour::Wet>>,
    pub furs: BTreeMap<String, std::sync::Arc<crate::fur::Fur>>,
    pub links: Vec<(String, String)>,
    pub afloat: Vec<String>,
    pub crews: Vec<String>,
    pub zones: Vec<crate::zone::Zone>,
    pub through: Vec<String>,
    pub names: BTreeMap<String, String>,
    pub scans: Vec<String>,
    pub clouds: BTreeMap<String, crate::glb_scene::Splat>,
    pub phys: BTreeMap<String, engine_api::Value>,
    pub notes: BTreeMap<String, engine_api::Value>,
    pub spans: BTreeMap<String, Vec<(String, u32)>>,
    pub gear: engine_api::Value,
    pub style: engine_api::Value,
    pub air: engine_api::Value,
    pub act: engine_api::Value,
    pub budget: engine_api::Value,
}

fn missing(kind: &str, name: &str, have: Vec<&String>) -> ApiError {
    let list: Vec<&str> = have.iter().take(30).map(|s| s.as_str()).collect();
    ApiError::not_found(format!("No {kind} named {name}")).with("name", name).with("have", list).hint(format!("See ctx.have for available {kind} names or stage.list for the full list"))
}

impl Stage {
    pub fn watch(&self) {
        self.objs.start();
        self.mats.start();
        self.texs.start();
        self.tiles.start();
        self.rigs.start();
        self.clips.start();
    }
    pub fn unwatch(&self) -> [Log; 6] {
        [self.objs.stop(), self.mats.stop(), self.texs.stop(), self.tiles.stop(), self.rigs.stop(), self.clips.stop()]
    }
    pub fn digest_at(&self, shelf: u32, k: &str) -> Option<u128> {
        match shelf {
            0 => self.objs.digest_of(k),
            1 => self.mats.digest_of(k),
            2 => self.texs.digest_of(k),
            3 => self.tiles.digest_of(k),
            4 => self.rigs.digest_of(k),
            _ => self.clips.digest_of(k),
        }
    }
    pub fn names_at(&self, shelf: u32) -> Option<u128> {
        Some(match shelf {
            0 => self.objs.names_now(),
            1 => self.mats.names_now(),
            2 => self.texs.names_now(),
            3 => self.tiles.names_now(),
            4 => self.rigs.names_now(),
            5 => self.clips.names_now(),
            _ => return None,
        })
    }
    pub fn obj(&self, id: &str) -> Result<&Obj, ApiError> {
        self.objs.get(id).ok_or_else(|| missing("object", id, self.objs.keys().collect()))
    }
    pub fn obj_mut(&mut self, id: &str) -> Result<&mut Obj, ApiError> {
        if !self.objs.contains_key(id) {
            return Err(missing("object", id, self.objs.keys().collect()));
        }
        Ok(self.objs.get_mut(id).expect("just checked"))
    }
    pub fn tex(&self, id: &str) -> Result<&Tex, ApiError> {
        self.texs.get(id).map(|t| t.as_ref()).ok_or_else(|| missing("texture", id, self.texs.keys().collect()))
    }
    pub fn rig(&self, id: &str) -> Result<&crate::rig::Rig, ApiError> {
        self.rigs.get(id).ok_or_else(|| missing("rig", id, self.rigs.keys().collect()))
    }
    pub fn clip(&self, id: &str) -> Result<&crate::clip::Clip, ApiError> {
        self.clips.get(id).ok_or_else(|| missing("clip", id, self.clips.keys().collect()))
    }
    pub fn back(&mut self, was: Stage) {
        let now = std::mem::replace(self, was);
        (self.mats, self.texs, self.tiles) = (now.mats, now.texs, now.tiles);
    }
    pub fn mat(&self, name: &str) -> Mat {
        self.mats.get(name).cloned().unwrap_or_default()
    }
    pub fn pick(&self, ids: &[String]) -> Result<Vec<String>, ApiError> {
        if ids.is_empty() {
            return Ok(self.objs.keys().cloned().collect());
        }
        for id in ids {
            self.obj(id)?;
        }
        Ok(ids.to_vec())
    }
}

pub fn stage(ctx: &mut Ctx) -> &mut Stage {
    ctx.get_mut::<Stage>()
}
