use crate::shelf::Digest;
use crate::stage::{Mat, Obj, Tex};
use std::sync::Arc;

pub use forge_mesh::digest::*;

impl Pack for Obj {
    fn put(&self, s: &mut impl Sink) {
        (self.mesh.put(s), self.xf.put(s), self.rig.put(s), self.follow.put(s), self.lod.put(s), self.inst.put(s), self.proto.put(s));
    }
    fn get(r: &mut In) -> Option<Obj> {
        Some(Obj { mesh: Pack::get(r)?, xf: Pack::get(r)?, rig: Pack::get(r)?, follow: Pack::get(r)?, lod: Pack::get(r)?, inst: Pack::get(r)?, proto: Pack::get(r)? })
    }
}

impl Pack for Mat {
    fn put(&self, s: &mut impl Sink) {
        self.kind.put(s);
        self.base.put(s);
        [&self.base_tex, &self.normal_tex, &self.data_tex, &self.emit_tex, &self.ao_tex].iter().for_each(|t| t.put(s));
        self.ao_uv2.put(s);
        crate::keep::alpha_out(self.alpha).put(s);
        self.two_sided.put(s);
        s.word(self.params.len() as u32);
        for (k, v) in &self.params {
            k.put(s);
            v.put(s);
        }
        self.recipe.put(s);
    }
    fn get(r: &mut In) -> Option<Mat> {
        let (kind, base) = (r.text()?, Pack::get(r)?);
        let mut t = || Option::<String>::get(r);
        let (base_tex, normal_tex, data_tex, emit_tex, ao_tex) = (t()?, t()?, t()?, t()?, t()?);
        let (ao_uv2, alpha, two_sided) = (bool::get(r)?, crate::keep::alpha_in(Pack::get(r)?)?, bool::get(r)?);
        let n = r.word()?;
        let params = (0..n).map(|_| Some((r.text()?, Vec::get(r)?))).collect::<Option<_>>()?;
        Some(Mat { kind, base, base_tex, normal_tex, data_tex, emit_tex, ao_tex, ao_uv2, alpha, two_sided, params, recipe: Pack::get(r)? })
    }
}

macro_rules! digest {
    ($($t:ty),*) => {
        $(impl Digest for $t {
            fn digest(&self) -> u128 {
                let mut h = Hash::default();
                self.put(&mut h);
                h.end()
            }
        })*
    };
}
digest!(Obj, Mat, Arc<Tex>, [f32; 2]);

macro_rules! told {
    ($($t:ty),*) => {
        $(impl Digest for $t {
            fn digest(&self) -> u128 {
                let mut h = Hash::default();
                h.text(&format!("{self:?}"));
                h.end()
            }
        })*
    };
}
told!(crate::rig::Rig, crate::clip::Clip);
