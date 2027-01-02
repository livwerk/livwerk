use crate::reel_cast::Cast;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, Frame};
use std::collections::BTreeSet;

pub struct Sight<'a> {
    pub w: u32,
    pub h: u32,
    pub id: &'a [u32],
    pub depth: &'a [f32],
}

impl<'a> Sight<'a> {
    pub fn of(f: &'a Frame) -> Sight<'a> {
        Sight { w: f.w, h: f.h, id: &f.id, depth: &f.depth }
    }
}

#[derive(Clone, Copy, Default)]
struct One {
    bare: bool,
    burnt: f32,
    black: f32,
    inside: f32,
    seen: f32,
    big: f32,
    block: Option<usize>,
    near: bool,
}

pub struct Watch {
    who: Vec<(usize, V3, V3)>,
    ids: Vec<usize>,
    coat: Vec<usize>,
    l: Vec<One>,
    pub shown: BTreeSet<u32>,
    fps: f32,
}

impl Watch {
    pub fn new(c: &Cast, subject: &[String], fps: f32) -> Watch {
        let ids = c.ids.iter().enumerate().filter(|(_, n)| subject.contains(n)).map(|(i, _)| i).collect();
        let coat = c.ids.iter().enumerate().filter(|(_, n)| c.st.furs.get(*n).is_some_and(|f| f.on.iter().any(|o| subject.contains(&o.0)))).map(|(i, _)| i).collect();
        Watch { who: c.points(subject, 400), ids, coat, l: Vec::new(), shown: BTreeSet::new(), fps }
    }

    pub fn see(&mut self, f: &Sight, shown: impl Iterator<Item = V3>, cam: &Camera, at: &[Xf]) {
        let n = f.id.len().max(1) as f32;
        self.shown.extend(f.id.iter().filter(|i| **i > 0));
        let (mut burnt, mut black) = (0u32, 0u32);
        for c in shown {
            let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            burnt += c.iter().all(|x| *x > 0.985) as u32;
            black += (l < 0.004) as u32;
        }
        let mut o = One { bare: f.id.iter().filter(|i| **i > 0).count() as f32 / n < 0.002, burnt: burnt as f32 / n, black: black as f32 / n, ..Default::default() };
        let aspect = f.w as f32 / f.h as f32;
        let (mut front, mut inside, mut seen) = (0f32, 0f32, 0f32);
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        let mut blocks: std::collections::BTreeMap<usize, u32> = Default::default();
        for (i, p, nrm) in &self.who {
            if at[*i].det().abs() < 1e-6 {
                continue;
            }
            let (p, nrm) = (at[*i].point(*p), at[*i].normal(*nrm));
            if dot(nrm, sub(cam.pos, p)) <= 0.0 {
                continue;
            }
            front += 1.0;
            let Some((x, y, _)) = cam.project(p, aspect) else { continue };
            (lo, hi) = ([lo[0].min(x), lo[1].min(y)], [hi[0].max(x), hi[1].max(y)]);
            if x.abs() >= 1.0 || y.abs() >= 1.0 {
                continue;
            }
            inside += 1.0;
            let k = ((1.0 - y) * 0.5 * f.h as f32) as usize * f.w as usize + ((x + 1.0) * 0.5 * f.w as f32) as usize;
            let far = dist(p, cam.pos);
            if f.id[k] as usize == i + 1 || self.coat.iter().any(|c| f.id[k] as usize == c + 1) || f.depth[k] > far * 0.97 - 1e-3 {
                seen += 1.0;
            } else if f.id[k] > 0 {
                *blocks.entry(f.id[k] as usize - 1).or_default() += 1;
            }
        }
        if front <= 0.0 {
            (o.inside, o.seen, o.big) = (1.0, 1.0, 1.0);
        } else {
            (o.inside, o.seen) = (inside / front, if inside > 0.0 { seen / inside } else { 1.0 });
            o.big = ((hi[0] - lo[0]) * 0.5).max((hi[1] - lo[1]) * 0.5);
            o.block = blocks.into_iter().filter(|(i, _)| !self.ids.contains(i)).max_by_key(|x| x.1).map(|x| x.0);
        }
        o.near = f.depth.iter().zip(f.id).filter(|(d, i)| **i > 0 && **d < 0.012).count() as f32 / n > 0.25;
        self.l.push(o);
    }

    pub fn tell(&self, names: &[String]) -> Vec<String> {
        let (l, n) = (&self.l, self.l.len());
        let when = |i: usize| format!("{:.1} s", i as f32 / self.fps);
        let most = |share: f32, f: &dyn Fn(&One) -> bool| { let hits: Vec<usize> = (0..n).filter(|i| f(&l[*i])).collect(); (!hits.is_empty() && hits.len() as f32 >= n as f32 * share).then(|| hits[0]) };
        let mut out = Vec::new();
        if let Some(i) = most(0.12, &|o| o.near) {
            out.push(format!("from {} the camera is inside a piece. Use another from or a wider frame", when(i)));
        } else if let Some(i) = most(0.5, &|o| o.bare) {
            out.push(format!("from {} the picture is empty. Point look at a piece instead of a point, or add follow: true", when(i)));
        } else if let Some(i) = most(0.5, &|o| o.inside < 0.1) {
            out.push(format!("from {} what look names is outside the picture. Add follow: true, look at where it ends up, or use a wider frame", when(i)));
        } else if let Some(i) = most(0.5, &|o| o.seen < 0.1) {
            let who = l[i].block.and_then(|b| names.get(b)).map_or("something else", |b| b);
            out.push(format!("from {} {who} hides what look names. Use another from", when(i)));
        } else if let Some(i) = most(0.5, &|o| o.big < 0.02) {
            out.push(format!("from {} what look names is too small to see. Use a tighter frame", when(i)));
        }
        if most(0.9, &|o| o.burnt > 0.9).is_some() {
            out.push("the picture is pure white. Lower the light".into());
        } else if most(0.9, &|o| o.black > 0.98).is_some() {
            out.push("the picture is black. Add a light or a sky".into());
        }
        out
    }
}
