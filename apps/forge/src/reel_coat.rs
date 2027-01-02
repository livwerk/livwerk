use crate::fur_cast::{Shapes, coats, skin, wear};
use crate::reel_cast::Cast;
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_trace::comb::Pose;
use engine_core_trace::reel::{Hair, Keys, Part};
use engine_core_trace::{Camera, Coat};
use std::sync::Arc;

impl Cast<'_> {
    pub fn dress(&mut self, cams: &[Camera], h: u32, fine: f32) {
        self.worn = wear(std::mem::take(&mut self.sc.pelts), cams, h, fine);
    }

    fn place<'s>(&'s self, at: &'s [Xf]) -> impl Fn(&str) -> Xf + 's {
        |id| self.ids.iter().position(|i| i == id).map_or(Xf::ID, |i| at[i])
    }

    pub fn coats(&self, t: f32) -> Result<Vec<Arc<Coat>>, ApiError> {
        Ok(coats(self.st, &self.worn, &self.shapes(t)?, &self.place(&self.at(t)), t).into_iter().map(Arc::new).collect())
    }

    fn poses(&self, t: f32, shapes: &Shapes) -> Vec<Pose> {
        let at = self.at(t);
        self.worn.iter().map(|w| w.fur.pose(&skin(self.st, &w.fur, shapes, &self.place(&at)), t, &w.fur.soak.as_ref().map_or_else(Vec::new, |s| s.at(t)))).collect()
    }

    pub fn hair(&self, t: f32) -> Result<Vec<Hair>, ApiError> {
        let shapes = self.shapes(t)?;
        Ok(self.worn.iter().map(|w| Arc::new(w.fur.plan(&w.level, (w.mat, w.obj)))).zip(self.poses(t, &shapes)).collect())
    }

    pub fn parts(&self) -> Vec<Part> {
        let mut base = 0;
        (0..self.ids.len()).filter(|i| self.pliant(*i)).map(|i| {
            let m = &self.st.objs[&self.ids[i]].mesh;
            base += m.nv() as u32;
            Part { first: self.sc.spans[i].0, base: base - m.nv() as u32, idx: m.idx.clone() }
        }).collect()
    }

    fn skinned(&self, t: f32, shapes: &Shapes) -> Vec<[f32; 4]> {
        let mut out = Vec::new();
        for i in (0..self.ids.len()).filter(|i| self.pliant(*i)) {
            let m = &self.st.objs[&self.ids[i]].mesh;
            let from = out.len();
            match shapes.get(&self.ids[i]).filter(|s| s.0.len() == m.nv()) {
                Some((p, n)) => out.extend(p.iter().zip(n).flat_map(|(p, n)| [[p[0], p[1], p[2], 0.0], [n[0], n[1], n[2], 0.0]])),
                None => {
                    out.resize(from + m.nv() * 2, [0.0; 4]);
                    for (k, v) in m.idx.iter().enumerate() {
                        let g = self.sc.spans[i].0 as usize + k / 3;
                        let (p, n) = (self.sc.soup.pos[g][k % 3], self.sc.soup.nrm[g][k % 3]);
                        out[from + *v as usize * 2] = [p[0], p[1], p[2], 0.0];
                        out[from + *v as usize * 2 + 1] = [n[0], n[1], n[2], 0.0];
                    }
                }
            }
            if let Some(l) = self.damp(i, t) {
                l.iter().take(m.nv()).enumerate().for_each(|(v, w)| out[from + v * 2 + 1][3] = *w);
            }
        }
        out
    }

    pub fn keys(&mut self, steps: &[f32]) -> Result<Keys, ApiError> {
        let mut k = Keys { times: Keys::times(steps), ..Default::default() };
        for t in k.times.clone() {
            let shapes = self.shapes(t)?;
            k.skins.push(self.skinned(t, &shapes));
            k.poses.push(self.poses(t, &shapes));
        }
        Ok(k)
    }
}
