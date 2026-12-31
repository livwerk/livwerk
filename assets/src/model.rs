use glam::{Mat4, Quat, Vec3};

#[derive(Clone)]
pub struct Node {
    pub name: String,
    pub parent: i32,
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
}

#[derive(Clone)]
pub struct MorphTarget {
    pub name: String,
    pub indices: Vec<u32>,
    pub deltas: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
}

#[derive(Clone)]
pub struct MeshPart {
    pub name: String,
    pub node: usize,
    pub material: i32,
    pub skin: i32,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    pub morphs: Vec<MorphTarget>,
    pub morph_default: Vec<f32>,
    pub dirs: Vec<[f32; 3]>,
    pub colors: Vec<[u8; 4]>,
}

#[derive(Clone)]
pub struct Skin {
    pub joints: Vec<usize>,
    pub inverse_bind: Vec<Mat4>,
}

#[derive(Clone)]
pub struct Material {
    pub name: String,
    pub base_color: [f32; 4],
    pub base_image: i32,
    pub double_sided: bool,
    pub alpha_mode: String,
}

impl Default for Material {
    fn default() -> Material {
        Material { name: String::new(), base_color: [1.0; 4], base_image: -1, double_sided: false, alpha_mode: "OPAQUE".to_string() }
    }
}

#[derive(Clone)]
pub struct Image {
    pub name: String,
    pub mime: String,
    pub bytes: std::sync::Arc<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelPath {
    Translation,
    Rotation,
    Scale,
}

#[derive(Clone)]
pub struct Channel {
    pub node: usize,
    pub path: ChannelPath,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
    pub step: bool,
}

#[derive(Clone, Debug)]
pub struct WeightTrack {
    pub names: Vec<String>,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
    pub step: bool,
}

#[derive(Clone)]
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<Channel>,
    pub weights: Vec<WeightTrack>,
    pub(crate) plan: ClipPlan,
}

#[derive(Clone, Default)]
pub(crate) struct ClipPlan {
    pub group: Vec<u32>,
    pub rep: Vec<u32>,
    pub fixed: Vec<Option<[f32; 3]>>,
}

impl Clip {
    pub fn new(name: String, duration: f32, channels: Vec<Channel>) -> Clip {
        let mut plan = ClipPlan::default();
        let same = |a: &Channel, b: &Channel| a.step == b.step && a.times.len() == b.times.len() && a.times.iter().zip(&b.times).all(|(x, y)| x.to_bits() == y.to_bits());
        for ch in &channels {
            let g = match plan.rep.iter().position(|r| same(&channels[*r as usize], ch)) {
                Some(g) => g,
                None => {
                    plan.rep.push(plan.group.len() as u32);
                    plan.rep.len() - 1
                }
            };
            plan.group.push(g as u32);
            let v = &ch.values;
            let flat = ch.path != ChannelPath::Rotation && v.len() >= 3 && v.iter().all(|x| x.is_finite()) && v.chunks_exact(3).all(|k| (0..3).all(|i| k[i].to_bits() == v[i].to_bits()));
            plan.fixed.push(flat.then(|| [v[0] + 0.0, v[1] + 0.0, v[2] + 0.0]));
        }
        Clip { name, duration, channels, weights: Vec::new(), plan }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub part: u32,
    pub corner: [u32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct AssetMark {
    pub name: String,
    pub pin: Option<(u32, [f32; 4])>,
    pub pos: [f32; 3],
    pub bone: Option<usize>,
}

pub struct Model {
    pub faces: Vec<Face>,
    pub marks: Vec<AssetMark>,
    pub nodes: Vec<Node>,
    pub order: Vec<usize>,
    pub parts: Vec<MeshPart>,
    pub skins: Vec<Skin>,
    pub materials: Vec<Material>,
    pub images: Vec<Image>,
    pub maps: Vec<Vec<(String, usize)>>,
    pub mat_params: Vec<Vec<(String, Vec<f32>)>>,
    pub notes: Vec<String>,
    pub clips: Vec<Clip>,
    pub scenery: Option<crate::scenery::Scenery>,
    pub scenery_maps: Vec<Vec<(String, std::sync::Arc<crate::scenery::StaticTexture>)>>,
    pub lods: Vec<Vec<(Vec<u32>, f32)>>,
    pub uv2: Vec<Vec<[f32; 2]>>,
    pub sway: Option<std::sync::Arc<crate::sway::Sway>>,
    pub rig: Option<std::sync::Arc<crate::rig::Rig>>,
    pub extras: crate::extras::Extras,
    pub(crate) bounds: std::sync::OnceLock<(Vec3, Vec3)>,
    pub digest: std::sync::OnceLock<[u64; 2]>,
}

pub(crate) fn node_order(parent: &[i32]) -> Vec<usize> {
    let mut order = Vec::with_capacity(parent.len());
    let mut done = vec![false; parent.len()];
    for start in 0..parent.len() {
        let mut chain = Vec::new();
        let mut i = start as i32;
        while i >= 0 && !done[i as usize] {
            chain.push(i as usize);
            done[i as usize] = true;
            i = parent[i as usize];
        }
        order.extend(chain.into_iter().rev());
    }
    order
}

impl Model {
    pub fn new(nodes: Vec<Node>, parts: Vec<MeshPart>) -> Model {
        if let Some((i, n)) = nodes.iter().enumerate().find(|(_, n)| n.parent >= nodes.len() as i32 || n.parent < -1) {
            panic!("Model::new:第 {i} 个节点 {} 的父节点号 {} 越界(共 {} 个节点;根写 -1)", n.name, n.parent, nodes.len());
        }
        let order = node_order(&nodes.iter().map(|n| n.parent).collect::<Vec<_>>());
        Model { faces: Vec::new(), marks: Vec::new(), nodes, order, parts, skins: Vec::new(), materials: Vec::new(), images: Vec::new(), maps: Vec::new(), mat_params: Vec::new(), notes: Vec::new(), clips: Vec::new(), scenery: None, scenery_maps: Vec::new(), lods: Vec::new(), uv2: Vec::new(), sway: None, rig: None, extras: Default::default(), bounds: Default::default(), digest: Default::default() }
    }

    pub fn scenery(materials: Vec<Material>, scenery: crate::scenery::Scenery) -> Result<Model, String> {
        scenery.check(materials.len())?;
        let root = Node { name: "scenery".into(), parent: -1, t: Vec3::ZERO, r: glam::Quat::IDENTITY, s: Vec3::ONE };
        let mut model = Model::new(vec![root], Vec::new());
        model.bounds = scenery.bounds().into();
        (model.materials, model.scenery) = (materials, Some(scenery));
        Ok(model)
    }

    pub fn node_index(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }

    pub fn clip_index(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }

    pub fn vertex_count(&self) -> usize {
        self.parts.iter().map(|p| p.positions.len()).sum::<usize>() + self.scenery.as_ref().map_or(0, |s| s.unique().1)
    }

    pub fn triangle_count(&self) -> usize {
        self.parts.iter().map(|p| p.indices.len() / 3).sum::<usize>() + self.scenery.as_ref().map_or(0, |s| s.triangle_count())
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        *self.bounds.get_or_init(|| {
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let rest = crate::Pose::rest(self).world;
            for p in &self.parts {
                let m = rest.get(p.node).copied().filter(|_| p.skin < 0).unwrap_or(Mat4::IDENTITY);
                for v in p.positions.iter().skip(if p.name.starts_with(crate::gltf_splat::HOST) { 3 } else { 0 }) {
                    let v = if m == Mat4::IDENTITY { Vec3::from(*v) } else { m.transform_point3(Vec3::from(*v)) };
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            if lo.x > hi.x { (Vec3::ZERO, Vec3::ZERO) } else { (lo, hi) }
        })
    }
}
