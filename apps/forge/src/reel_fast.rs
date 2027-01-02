use crate::gpu::{Film, Live};
use crate::photo::View;
use crate::plume::Now;
use crate::reel_cast::Cast;
use crate::reel_clean::exposure;
use engine_core_mesh::v::*;
use engine_core_trace::reel::{FLOW, LIVE, LOST, RIGID, SOFT, Step};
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
    pub scale: Option<f32>,
}

pub struct Take<'a> {
    pub set: &'a Setup,
    pub view: Option<&'a View>,
    pub size: (u32, u32),
    pub still: bool,
}

impl Cast<'_> {
    fn traces(&self, t: f32) -> (Vec<[u32; 4]>, Vec<(u32, [V3; 3])>) {
        let mut kinds: Vec<[u32; 4]> = self.live().into_iter().map(|l| [RIGID | if l { LIVE } else { 0 }, 0, 0, 0]).collect();
        let mut flow = Vec::new();
        for i in (0..self.ids.len()).filter(|i| self.pliant(*i)) {
            let m = &self.st.objs[&self.ids[i]].mesh;
            let own = self.st.motions.get(&self.ids[i]).and_then(|m| m.flow(t)).filter(|f| f.len() == m.nv());
            kinds[i][0] |= if own.is_some() { FLOW } else { SOFT };
            if let Some(f) = own {
                let (first, n) = self.sc.spans[i];
                flow.extend((0..n).map(|k| (first + k, m.tri(k as usize).map(|v| f[v]))));
            }
        }
        self.loose().into_iter().for_each(|i| kinds[i as usize][0] |= LOST);
        for (i, l) in self.streams(t) {
            kinds[i][0] = kinds[i][0] & LIVE | FLOW;
            flow.extend(l.into_iter().enumerate().map(|(k, v)| (self.sc.spans[i].0 + k as u32, v)));
        }
        (kinds, flow)
    }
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
        let (kinds, flow) = if a.still { (vec![[RIGID; 4]; cast.ids.len()], Vec::new()) } else { cast.traces(t) };
        let at = cast.at(t);
        let film = self.film.as_mut().ok_or("The film is not set up")?;
        film.take(&self.live, self.slot, a.set, Step { cam, at: at.clone(), time: t, kinds, flow }, photo.as_deref())?;
        Ok(Mark { slot: self.slot, cam, at, air })
    }
}
