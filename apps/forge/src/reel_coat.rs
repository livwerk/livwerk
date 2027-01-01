use crate::fur_cast::{coats, wear};
use crate::reel_cast::Cast;
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, Coat};
use std::collections::BTreeMap;
use std::sync::Arc;

impl Cast<'_> {
    pub fn dress(&mut self, cams: &[Camera], h: u32, fine: f32, t: f32) -> Result<(), ApiError> {
        self.worn = wear(std::mem::take(&mut self.sc.pelts), cams, h, fine);
        self.sc.coats = self.coats(t)?;
        Ok(())
    }

    pub fn ruffles(&self) -> bool {
        let live = self.live();
        self.worn.iter().any(|w| w.fur.want.wet.len() > 1 || w.fur.sway.is_some() || w.fur.on.iter().any(|(id, _)| self.ids.iter().position(|i| i == id).is_some_and(|i| live[i])))
    }

    pub fn coats(&self, t: f32) -> Result<Vec<Arc<Coat>>, ApiError> {
        if self.worn.is_empty() {
            return Ok(Vec::new());
        }
        let (at, shapes) = (self.at(t), self.shapes(t)?);
        let spot: BTreeMap<&str, usize> = self.ids.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
        Ok(coats(self.st, &self.worn, &shapes, &|id| spot.get(id).map_or(Xf::ID, |i| at[*i]), t).into_iter().map(Arc::new).collect())
    }
}
