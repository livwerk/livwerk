use crate::fur_cast::{coats, wear};
use crate::reel_cast::Cast;
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, Coat};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Fan(Vec<(f32, Vec<Arc<Coat>>)>);

impl Fan {
    pub fn at(&self, t: f32) -> Vec<Arc<Coat>> {
        let l = &self.0;
        let i = l.partition_point(|k| k.0 <= t).clamp(1, l.len().max(2) - 1);
        let (Some(a), Some(b)) = (l.get(i - 1), l.get(i)) else { return l.first().map(|k| k.1.clone()).unwrap_or_default() };
        let k = ((t - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0);
        if k < 1e-4 || k > 0.9999 {
            return if k < 0.5 { a.1.clone() } else { b.1.clone() };
        }
        a.1.iter().zip(&b.1).map(|(x, y)| Arc::new(Coat { pts: x.pts.iter().zip(&y.pts).map(|(p, q)| core::array::from_fn(|j| p[j] + (q[j] - p[j]) * k)).collect(), ..x.bare() })).collect()
    }
}

impl Cast<'_> {
    pub fn fan(&self, times: &[f32]) -> Result<Fan, ApiError> {
        let (lo, hi) = times.iter().fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(*t), b.max(*t)));
        let n = times.len().min(3);
        Ok(Fan((0..n).map(|i| { let t = if n > 1 { lo + (hi - lo) * i as f32 / (n - 1) as f32 } else { lo }; Ok((t, self.coats(t)?)) }).collect::<Result<_, ApiError>>()?))
    }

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
