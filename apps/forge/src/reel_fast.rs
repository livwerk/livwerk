use crate::gpu::{Film, Live};
use crate::photo::View;
use crate::plume::Now;
use crate::reel_cast::Cast;
use crate::reel_clean::exposure;
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_trace::reel::{FLOW, Keys, LIVE, LOST, RIGID, SOFT, Step};
use engine_core_trace::{Camera, Setup};

pub struct Mark {
    pub slot: usize,
    pub cam: Camera,
    pub at: Vec<Xf>,
    pub air: Vec<Now>,
}

pub struct Rig {
    pub live: Box<Live>,
    pub film: Option<Box<Film>>,
    pub slot: usize,
    pub last: Option<usize>,
    pub scale: Option<f32>,
}

pub struct Take<'a> {
    pub set: &'a Setup,
    pub view: Option<&'a View>,
    pub size: (u32, u32),
    pub still: bool,
    pub weight: f32,
}

impl Cast<'_> {
    fn traces(&self) -> Vec<[u32; 4]> {
        let mut kinds: Vec<[u32; 4]> = self.live().into_iter().map(|l| [RIGID | if l { LIVE } else { 0 }, 0, 0, 0]).collect();
        (0..self.ids.len()).filter(|i| self.pliant(*i)).for_each(|i| kinds[i][0] |= SOFT);
        self.loose().into_iter().for_each(|i| kinds[i as usize][0] |= LOST);
        self.flows.iter().for_each(|(i, _)| kinds[*i][0] = kinds[*i][0] & LIVE | FLOW);
        kinds
    }
}

pub fn place(live: &mut Live, cast: &mut Cast, keys: &Keys, t: f32, eye: (&Camera, f32)) -> Result<Vec<Xf>, ApiError> {
    let oops = |e: String| ApiError::new("gpu", e);
    let (at, changed, mut tris) = cast.step(t, false, Some(eye))?;
    for (i, f) in &cast.flows {
        let (first, slots) = cast.sc.spans[*i];
        if live.pour(first, slots, cast.sink(*i), f).is_err() {
            tris.extend(cast.spill(*i, t));
        }
    }
    if changed || !tris.is_empty() || !keys.is_empty() || !cast.flows.is_empty() {
        live.moved(&at, &tris, keys.at(t)).map_err(oops)?;
    }
    if cast.paint(t) {
        live.repaint(&cast.sc.sc.mats).map_err(oops)?;
    }
    Ok(at)
}

impl Rig {
    pub fn take(&mut self, cast: &Cast, a: &Take, (t, cam): (f32, Camera), air: Vec<Now>) -> Result<Mark, String> {
        let (w, h) = a.size;
        let photo: Option<Vec<V3>> = a.view.map(|v| engine_core_trace::par::rows(h, 0, &|y| (0..w).map(|x| {
            let d = cam.ray((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0, w as f32 / h as f32).1;
            v.through(&cam, d, x, y)
        }).collect::<Vec<V3>>()).concat());
        if self.scale.is_none() {
            let l = self.live.light()?;
            let rgb: Vec<V3> = match &photo {
                Some(p) => l.iter().zip(p).map(|(c, b)| madd([c[0], c[1], c[2]], *b, 1.0 - c[3])).collect(),
                None => l.iter().map(|c| [c[0], c[1], c[2]]).collect(),
            };
            self.scale = Some(exposure(&rgb));
        }
        let kinds = if a.still { vec![[RIGID; 4]; cast.ids.len()] } else { cast.traces() };
        let at = cast.at(t);
        let film = self.film.as_mut().ok_or("The film is not set up")?;
        film.take(&self.live, self.slot, a.set, Step { cam, at: at.clone(), time: t, kinds }, photo.as_deref())?;
        film.settle(self.slot, self.last, a.weight)?;
        self.last = (!a.still).then_some(self.slot);
        Ok(Mark { slot: self.slot, cam, at, air })
    }
}
