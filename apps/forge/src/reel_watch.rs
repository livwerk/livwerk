use crate::reel_cast::Cast;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, Frame};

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
    luma: f32,
    burnt: f32,
    black: f32,
    inside: f32,
    seen: f32,
    spot: [f32; 2],
    big: f32,
    block: Option<usize>,
    near: bool,
}

pub struct Watch {
    who: Vec<(usize, V3, V3)>,
    ids: Vec<usize>,
    coat: Vec<usize>,
    l: Vec<One>,
    fps: f32,
}

impl Watch {
    pub fn new(c: &Cast, subject: &[String], fps: f32) -> Watch {
        let ids = c.ids.iter().enumerate().filter(|(_, n)| subject.contains(n)).map(|(i, _)| i).collect();
        let coat = c.ids.iter().enumerate().filter(|(_, n)| c.st.furs.get(*n).is_some_and(|f| f.on.iter().any(|o| subject.contains(&o.0)))).map(|(i, _)| i).collect();
        Watch { who: c.points(subject, 400), ids, coat, l: Vec::new(), fps }
    }

    pub fn see(&mut self, f: &Sight, shown: impl Iterator<Item = V3>, cam: &Camera, at: &[Xf]) {
        let n = f.id.len().max(1) as f32;
        let (mut luma, mut burnt, mut black) = (0f32, 0u32, 0u32);
        for c in shown {
            let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            luma += l;
            burnt += c.iter().all(|x| *x > 0.985) as u32;
            black += (l < 0.004) as u32;
        }
        let mut o = One { luma: luma / n, burnt: burnt as f32 / n, black: black as f32 / n, ..Default::default() };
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
            o.spot = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
            o.big = ((hi[0] - lo[0]) * 0.5).max((hi[1] - lo[1]) * 0.5);
            o.block = blocks.into_iter().filter(|(i, _)| !self.ids.contains(i)).max_by_key(|x| x.1).map(|x| x.0);
        }
        o.near = f.depth.iter().zip(f.id).filter(|(d, i)| **i > 0 && **d < 0.012).count() as f32 / n > 0.25;
        self.l.push(o);
    }

    pub fn tell(&self, names: &[String]) -> Vec<String> {
        let (l, n) = (&self.l, self.l.len());
        if n == 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let when = |i: usize| format!("{:.1} 秒", i as f32 / self.fps);
        let many = |f: &dyn Fn(&One) -> bool| { let hits: Vec<usize> = (0..n).filter(|i| f(&l[*i])).collect(); (hits.len() as f32 >= (n as f32 * 0.12).max(1.0)).then(|| (hits[0], hits.len())) };
        if let Some((i, _)) = many(&|o| o.near) {
            out.push(format!("第 {} 起镜头钻进了物体里:换个 from,或把 frame 放宽", when(i)));
        }
        if !self.who.is_empty() {
            if let Some((i, _)) = many(&|o| o.inside < 0.35 && o.big < 1.6) {
                out.push(format!("第 {} 起主体出画了:写 follow: true 跟着它,或把 frame 放宽", when(i)));
            }
            if let Some((i, _)) = many(&|o| o.inside >= 0.35 && o.seen < 0.45) {
                let who = l[i].block.and_then(|b| names.get(b)).map_or(String::new(), |b| format!("被 {b} "));
                out.push(format!("第 {} 起主体{who}挡住大半:换个 from", when(i)));
            }
            if let Some((i, _)) = many(&|o| o.big < 0.04) {
                out.push(format!("第 {} 起主体小得看不清:frame 收紧些", when(i)));
            }
        }
        let fast = (1..n).filter(|i| { let (a, b) = (l[i - 1].spot, l[*i].spot); l[*i].inside > 0.2 && ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() * self.fps > 2.6 }).count();
        if fast as f32 > n as f32 * 0.15 {
            out.push("画面动得太快,看不清:加长秒数,或让起止的样子差得少些".into());
        }
        let jump = (2..n).filter(|i| { let (a, b, c) = (l[i - 2].luma, l[i - 1].luma, l[*i].luma); (b - a) * (c - b) < 0.0 && (b - a).abs().min((c - b).abs()) > 0.03 + 0.12 * b }).count();
        if jump > 2 {
            out.push(format!("画面忽明忽暗({jump} 处):看看灯、发光的东西是不是在闪"));
        }
        let mean = |f: &dyn Fn(&One) -> f32| l.iter().map(f).sum::<f32>() / n as f32;
        if mean(&|o| o.burnt) > 0.35 {
            out.push("过曝:三成以上的画面是死白,film.sky 的 gain 调小".into());
        }
        if mean(&|o| o.luma) < 0.012 && mean(&|o| o.black) > 0.7 {
            out.push("太暗:七成以上是死黑,加灯或把 film.sky 的 gain 调大".into());
        }
        out
    }
}
