use crate::model::Model;
use glam::{Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Trs {
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
}

pub struct Pose {
    pub local: Vec<Trs>,
    pub world: Vec<Mat4>,
}

impl Pose {
    pub fn rest(model: &Model) -> Pose {
        let mut p = Pose { local: Vec::new(), world: vec![Mat4::IDENTITY; model.nodes.len()] };
        p.reset(model);
        p.update_world(model);
        p
    }

    pub fn reset(&mut self, model: &Model) {
        self.local.clear();
        self.local.extend(model.nodes.iter().map(|n| Trs { t: n.t, r: n.r, s: n.s }));
    }

    pub fn update_world(&mut self, model: &Model) {
        for &i in &model.order {
            let l = &self.local[i];
            let m = Mat4::from_scale_rotation_translation(l.s, l.r, l.t);
            let p = model.nodes[i].parent;
            self.world[i] = if p >= 0 { self.world[p as usize] * m } else { m };
        }
    }
}
