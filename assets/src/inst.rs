use crate::glb::Glb;
use crate::model::{MeshPart, Model};
use glam::{Mat4, Quat, Vec3};
use serde_json::Value;

pub(crate) fn read(g: &Glb, node: &Value) -> Result<Vec<Mat4>, String> {
    let at = &node["extensions"]["EXT_mesh_gpu_instancing"]["attributes"];
    if !at.is_object() {
        return Ok(Vec::new());
    }
    let get = |k: &str| -> Result<Vec<f32>, String> { at[k].as_u64().map_or(Ok(Vec::new()), |i| g.floats(i as usize).map(|x| x.1)) };
    let (t, r, s) = (get("TRANSLATION")?, get("ROTATION")?, get("SCALE")?);
    let n = (t.len() / 3).max(r.len() / 4).max(s.len() / 3);
    let v3 = |l: &[f32], i: usize, d: f32| l.get(i * 3..i * 3 + 3).map_or(Vec3::splat(d), Vec3::from_slice);
    Ok((0..n).map(|i| {
        let q = r.get(i * 4..i * 4 + 4).map_or(Quat::IDENTITY, |q| Quat::from_xyzw(q[0], -q[1], -q[2], q[3]).normalize());
        let p = v3(&t, i, 0.0);
        Mat4::from_scale_rotation_translation(v3(&s, i, 1.0), q, Vec3::new(-p.x, p.y, p.z))
    }).collect())
}

fn repeat(p: &mut MeshPart, list: &[Mat4], uv2: Option<&mut Vec<[f32; 2]>>, lods: Option<&mut Vec<(Vec<u32>, f32)>>) {
    let n = p.positions.len();
    let k = list.len();
    let (pos, nrm, dirs, idx) = (std::mem::take(&mut p.positions), std::mem::take(&mut p.normals), std::mem::take(&mut p.dirs), std::mem::take(&mut p.indices));
    let many = |from: &[u32]| -> Vec<u32> {
        list.iter().enumerate().flat_map(|(i, m)| {
            let (base, turn) = ((i * n) as u32, m.determinant() < 0.0);
            from.chunks_exact(3).flat_map(move |t| if turn { [t[0] + base, t[2] + base, t[1] + base] } else { [t[0] + base, t[1] + base, t[2] + base] })
        }).collect()
    };
    p.indices = many(&idx);
    for m in list {
        let back = m.inverse().transpose();
        p.positions.extend(pos.iter().map(|v| m.transform_point3(Vec3::from(*v)).to_array()));
        p.normals.extend(nrm.iter().map(|v| back.transform_vector3(Vec3::from(*v)).normalize_or_zero().to_array()));
        p.dirs.extend(dirs.iter().map(|v| m.transform_vector3(Vec3::from(*v)).normalize_or_zero().to_array()));
    }
    p.uvs = p.uvs.repeat(k);
    p.joints = p.joints.repeat(k);
    p.weights = p.weights.repeat(k);
    p.colors = p.colors.repeat(k);
    if let Some(u) = uv2 {
        *u = u.repeat(k);
    }
    for l in lods.into_iter().flatten() {
        l.0 = many(&l.0);
    }
    for t in &mut p.morphs {
        let (at, d, q) = (std::mem::take(&mut t.indices), std::mem::take(&mut t.deltas), std::mem::take(&mut t.normals));
        for (i, m) in list.iter().enumerate() {
            t.indices.extend(at.iter().map(|v| v + (i * n) as u32));
            t.deltas.extend(d.iter().map(|v| m.transform_vector3(Vec3::from(*v)).to_array()));
            t.normals.extend(q.iter().map(|v| m.transform_vector3(Vec3::from(*v)).to_array()));
        }
    }
}

impl Model {
    pub fn twin(&self) -> Model {
        let mut m = Model::new(self.nodes.clone(), self.parts.clone());
        (m.faces, m.marks, m.skins, m.materials, m.images) = (self.faces.clone(), self.marks.clone(), self.skins.clone(), self.materials.clone(), self.images.clone());
        (m.maps, m.mat_params, m.notes, m.clips) = (self.maps.clone(), self.mat_params.clone(), self.notes.clone(), self.clips.clone());
        (m.lods, m.uv2, m.sway, m.rig, m.extras) = (self.lods.clone(), self.uv2.clone(), self.sway.clone(), self.rig.clone(), self.extras.clone());
        m
    }

    pub fn spread(mut self, all: bool) -> Model {
        for (i, list) in self.extras.inst.iter_mut().enumerate() {
            if list.is_empty() || !all && list.iter().all(|m| m.determinant() > 0.0) {
                continue;
            }
            if let Some(p) = self.parts.get_mut(i) {
                repeat(p, &std::mem::take(list), self.uv2.get_mut(i), self.lods.get_mut(i));
            }
        }
        self.bounds = Default::default();
        self
    }

    pub fn instanced(&self) -> bool {
        self.extras.inst.iter().any(|l| !l.is_empty())
    }
}
