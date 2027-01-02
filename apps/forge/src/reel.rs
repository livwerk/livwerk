use crate::args;
use crate::photo::View;
use crate::plume::{self, Now};
use crate::reel_cast::{Cast, Slow};
use crate::reel_clean::clean;
use crate::reel_skin::Lit;
use crate::reel_fast::{self, Mark, Take};
use crate::reel_out::{Enc, bright, bytes, paste, thumb};
use crate::reel_watch::{Sight, Watch};
use crate::stage::{Stage, Tex};
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use engine_core_trace::reel::Keys;
use engine_core_trace::{Camera, Frame, Setup, Shot, display};
use std::collections::VecDeque;
use std::time::Instant;

const OPENING: u32 = 4;

struct Eyes(Vec<Vec<f32>>);

impl Eyes {
    fn read(a: &Value) -> Result<Eyes, ApiError> {
        let eyes = Eyes(a["cam"].as_array().into_iter().flatten().map(|k| k.as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect::<Vec<f32>>()).collect());
        if eyes.0.is_empty() || eyes.0.iter().any(|k| k.len() != 12) {
            return Err(args::bad("cam", "Each moment needs 12 numbers: position, direction, up, tangent of half the view angle, focus distance, aperture radius", &Value::Null));
        }
        Ok(eyes)
    }

    fn at(&self, q: f32) -> Camera {
        let q = q.clamp(0.0, (self.0.len() - 1) as f32);
        let i = (q as usize).min(self.0.len() - 1);
        let (a, b, k) = (&self.0[i], &self.0[(i + 1).min(self.0.len() - 1)], q - i as f32);
        let m = |j: usize| a[j] + (b[j] - a[j]) * k;
        let fwd = norm([m(3), m(4), m(5)]);
        let right = norm_or(cross([m(6), m(7), m(8)], fwd), X);
        Camera { pos: [m(0), m(1), m(2)], fwd, right, up: cross(fwd, right), tan_half: m(9), ortho: None, shift: [0.0; 2], aperture: m(11), focus: m(10) }
    }

    fn still(&self) -> bool {
        self.0.iter().all(|x| *x == self.0[0])
    }
}

enum Rig {
    Fast(reel_fast::Rig),
    Slow(Box<Slow>),
}

struct Look<'a> {
    set: Setup,
    bounces: u32,
    cast: Cast<'a>,
    rig: Rig,
    size: (u32, u32),
    lamps: usize,
    vols: usize,
    deep: Option<V3>,
    air: Vec<Now>,
    back: bool,
    strength: f32,
    took: [f64; 2],
    lit: Lit,
}

impl Look<'_> {
    fn shot<'s>(sc: &'s engine_core_trace::Scene, set: &'s Setup, bounces: u32, seed: u32, back: bool) -> Shot<'s> {
        let mut s = Shot::new(sc, set);
        (s.bounces, s.seed, s.backdrop) = (bounces, seed, back);
        s
    }

    fn keep(&mut self, fr: Option<Frame>, (t, cam): (f32, Camera), view: Option<&View>, (still, weight): (bool, u32)) -> Result<Kept, ApiError> {
        let air = std::mem::take(&mut self.air);
        match (&mut self.rig, fr) {
            (Rig::Fast(r), _) => r.take(&self.cast, &Take { set: &self.set, view, size: self.size, still, weight: weight as f32 }, (t, cam), air).map(Kept::Hard).map_err(|e| ApiError::new("gpu", e)),
            (_, Some(fr)) => {
                let fr = clean(fr, &cam, &self.set, view, if self.strength > 0.0 { self.strength } else { 0.0 });
                Ok(Kept::Soft(Box::new(fr), Mark { slot: 0, cam, at: self.cast.at(t), air }))
            }
            _ => Err(ApiError::new("gpu", "The film lost a frame")),
        }
    }

    fn frame(&mut self, steps: &[(f32, Camera)], spp: u32, seed: u32, slot: usize) -> Result<Option<Frame>, ApiError> {
        let each = (spp / steps.len() as u32).max(1);
        let oops = |e: String| ApiError::new("gpu", e);
        let mut parts = Vec::new();
        let to = plume::sun(&self.set).0;
        let many = self.cast.st.plumes.len();
        let now: Vec<Option<Now>> = self.cast.st.plumes.iter().map(|p| p.at(steps[0].0, to)).collect();
        for (k, n) in now.iter().enumerate().take(many) {
            self.set.lamps[self.lamps + k] = n.as_ref().map_or_else(plume::dark, plume::lamp);
        }
        self.air = now.into_iter().flatten().collect();
        let t0 = Instant::now();
        let mut keys = Keys::default();
        if let Rig::Fast(r) = &mut self.rig {
            r.slot = slot;
            r.live.clear().map_err(oops)?;
            keys = self.cast.keys(&steps.iter().map(|s| s.0).collect::<Vec<f32>>())?;
            r.live.keys(&keys).map_err(oops)?;
        }
        self.took[0] += t0.elapsed().as_secs_f64();
        for (i, (t, cam)) in steps.iter().enumerate() {
            let (t0, eye) = (Instant::now(), (cam, self.size.0 as f32 / self.size.1 as f32));
            self.set.cam = *cam;
            self.set.time = *t;
            self.set.open = self.cast.open;
            self.set.fog.vols.truncate(self.vols);
            self.set.fog.vols.extend(self.cast.mist(*t, cam.pos));
            self.lit.shine(&mut self.set, *t);
            match &mut self.rig {
                Rig::Fast(r) => {
                    reel_fast::place(&mut r.live, &mut self.cast, &keys, *t, eye)?;
                    if let Some(f) = r.film.as_mut().filter(|_| i == 0) {
                        f.mark(&r.live, r.slot).map_err(oops)?;
                    }
                    self.took[1] += t0.elapsed().as_secs_f64();
                    r.live.aim(&Self::shot(&self.cast.sc.sc, &self.set, self.bounces, seed, self.back)).map_err(oops)?;
                    r.live.gather(each).map_err(oops)?;
                }
                Rig::Slow(s) => {
                    let tris = self.cast.step(*t, true, Some(eye))?.2;
                    self.cast.paint(*t);
                    let mut sc = s.scene(&self.cast, &tris);
                    sc.dress(&self.cast.coats(*t)?);
                    self.took[0] += t0.elapsed().as_secs_f64();
                    parts.push(engine_core_trace::frame::render(&Self::shot(&sc, &self.set, self.bounces, seed + i as u32 * 7919, self.back), self.size.0, self.size.1, each));
                }
            }
        }
        let mut out = Frame::average(parts);
        if let (Some(c), Some(f)) = (self.deep, &mut out) {
            f.rgb.iter_mut().zip(&mut f.alpha).for_each(|(p, a)| (*p, *a) = (madd(*p, c, 1.0 - *a), 1.0));
        }
        Ok(out)
    }
}

struct Out {
    enc: Enc,
    hdr: Option<Enc>,
    watch: Watch,
    auto: Option<f32>,
    strength: f32,
    picks: [usize; 3],
    thumbs: Vec<Tex>,
    size: (u32, u32),
    cost: [f64; 4],
    wide: u32,
    style: Value,
}

type Px = (Vec<u8>, Vec<u8>);

enum Kept {
    Soft(Box<Frame>, Mark),
    Hard(Mark),
}

impl Out {
    fn paint(&mut self, l: &[&Kept], mid: usize, look: &mut Look) -> Result<Px, ApiError> {
        let t0 = Instant::now();
        let (set, oops) = (&look.set, |e: String| ApiError::new("gpu", e));
        let (mut fr, cam, at, air) = match (l[mid], &mut look.rig) {
            (Kept::Hard(m), Rig::Fast(reel_fast::Rig { film: Some(film), scale, .. })) => {
                let near: Vec<(usize, f32)> = l.iter().enumerate().filter(|(j, _)| *j != mid).filter_map(|(j, k)| if let Kept::Hard(k) = k { Some((k.slot, if j.abs_diff(mid) == 1 { 0.95 } else { 0.75 })) } else { None }).collect();
                film.clean(m.slot, &near, self.strength, scale.unwrap_or(1.0), set.fog.on() && look.back && film.smart()).map_err(oops)?;
                let plain = m.air.is_empty() && self.hdr.is_none() && self.style["post"].as_array().is_none_or(|p| p.is_empty());
                if plain && (self.auto.is_some() || set.display.auto <= 0.0) {
                    self.cost[1] += t0.elapsed().as_secs_f64();
                    let t0 = Instant::now();
                    let s = film.show(m.slot, &set.display, &m.cam, self.auto.unwrap_or(1.0)).map_err(oops)?;
                    let lut = crate::color::lut();
                    self.watch.see(&Sight { w: self.size.0, h: self.size.1, id: &s.id, depth: &s.depth }, s.px.chunks_exact(3).map(|p| [0, 1, 2].map(|k| lut[p[k] as usize])), &m.cam, &m.at);
                    self.cost[2] += t0.elapsed().as_secs_f64();
                    return Ok((s.px, Vec::new()));
                }
                (film.frame(m.slot).map_err(oops)?, m.cam, &m.at, &m.air)
            }
            (Kept::Soft(f, m), _) => (Frame::clone(f), m.cam, &m.at, &m.air),
            _ => return Err(oops("The film lost a frame".into())),
        };
        plume::paint(&mut fr, air, &cam, set, self.thumbs.len() as u32);
        self.cost[1] += t0.elapsed().as_secs_f64();
        let t0 = Instant::now();
        let auto = *self.auto.get_or_insert_with(|| display::meter(&fr, set.display.auto));
        let mut shown = display::present(&fr, &set.display, &cam, auto);
        crate::style::after(&mut shown, self.size.0 as usize, &self.style, (1, set.time), None);
        self.watch.see(&Sight::of(&fr), shown.iter().copied(), &cam, at);
        let px = (bytes(&shown, self.size.0), if self.hdr.is_some() { bright(&fr.rgb, self.size.0, auto * set.display.exposure) } else { Vec::new() });
        self.cost[2] += t0.elapsed().as_secs_f64();
        Ok(px)
    }

    fn put(&mut self, i: usize, (px, wide): &Px) -> Result<(), ApiError> {
        for _ in self.picks.iter().filter(|p| **p == i) {
            self.thumbs.push(thumb(px, self.size.0, self.size.1, self.wide));
        }
        let t0 = Instant::now();
        let r = self.enc.put(px).and_then(|_| self.hdr.as_mut().map_or(Ok(()), |h| h.put(wide)));
        self.cost[3] += t0.elapsed().as_secs_f64();
        r
    }
}

struct Open<'a> {
    look: Look<'a>,
    eyes: Eyes,
    device: String,
    fallback: Option<String>,
}

fn open<'a>(st: &'a Stage, set: Setup, back: bool, a: &Value, (w, h): (u32, u32), film: bool) -> Result<Open<'a>, ApiError> {
    let from = args::f(a, "from", 0.0);
    let eyes = Eyes::read(a)?;
    let n = (eyes.0.len() - 1).max(1);
    let mut cast = Cast::new(st, a)?;
    crate::voice::lap("film: scene");
    cast.dress(&(0..=n).map(|f| eyes.at(f as f32)).collect::<Vec<Camera>>(), h);
    if cast.sc.tris() == 0 && cast.worn.is_empty() {
        return Err(ApiError::new("empty", "The scene is empty"));
    }
    let mut set = set;
    set.cam = eyes.at(0.0);
    let lamps = set.lamps.len();
    let vols = set.fog.vols.len();
    set.fog.vols.extend(cast.mist(from, set.cam.pos));
    let lit = Lit::new(&set, &a["lights"]);
    set.lamps.extend(st.plumes.iter().map(|_| plume::dark()));
    let bounces = args::u(a, "bounces", 5).clamp(1, 16);
    let fast = if args::s(a, "device", "auto") == "cpu" {
        Err("cpu requested".to_string())
    } else {
        let (hair, parts) = (cast.hair(from)?, cast.parts());
        crate::voice::lap("film: strands");
        crate::gpu::guard(|| {
            let live = crate::gpu::live(&Look::shot(&cast.sc.sc, &set, bounces, 1, back), &cast.sc, &hair, &parts, &cast.live(), w, h)?;
            let film = if film { Some(Box::new(crate::gpu::Film::new(w, h, args::b(a, "ai", true))?)) } else { None };
            Ok((reel_fast::Rig { live: Box::new(live), film, slot: 0, last: None, scale: None }, crate::gpu::describe()?))
        })
    };
    let mut deep = None;
    let (rig, device, fallback) = match fast {
        Ok((r, d)) => (Rig::Fast(r), d, None),
        Err(e) => {
            deep = cast.sunk(&mut set);
            (Rig::Slow(Box::new(Slow::new(&cast))), "cpu".to_string(), Some(format!("Using the CPU, which is much slower and cleans each frame on its own, so expect more noise. Use a graphics card, or raise spp in film(): {e}")))
        }
    };
    crate::voice::lap("film: graphics card");
    Ok(Open { look: Look { strength: args::f(a, "denoise", 0.6), set, bounces, cast, rig, size: (w, h), lamps, vols, deep, air: Vec::new(), back, took: [0.0; 2], lit }, eyes, device, fallback })
}

pub fn one(st: &Stage, set: Setup, back: bool, a: &Value, size: (u32, u32), spp: u32) -> Result<(Frame, String, Option<String>), ApiError> {
    let mut o = open(st, set, back, a, size, false)?;
    let (eye, t) = (o.eyes.at(0.0), args::f(a, "from", 0.0));
    let spp = if matches!(o.look.rig, Rig::Slow(_)) { spp.min(64) } else { spp };
    let fr = match (o.look.frame(&[(t, eye)], spp, args::u(a, "seed", 1), 0)?, &o.look.rig) {
        (Some(f), _) => f,
        (None, Rig::Fast(r)) => r.live.finish().map_err(|e| ApiError::new("gpu", e))?,
        _ => return Err(ApiError::new("gpu", "The picture was lost")),
    };
    Ok((fr, o.device, o.fallback))
}

pub fn probe(st: &Stage, set: Setup, view: Option<View>, a: &Value) -> Result<Value, ApiError> {
    let auto = set.display.auto;
    let (fr, ..) = one(st, set, view.is_none(), a, (192, 108), 24)?;
    Ok(json!({"meter": display::meter(&fr, auto)}))
}

pub fn shoot(st: &Stage, set: Setup, view: Option<View>, mark: &str, a: &Value) -> Result<Value, ApiError> {
    let (t0, was) = (Instant::now(), crate::gpu::spent());
    let path = args::path(a, "path")?;
    let size = args::floats(a, "size");
    let (w, h) = (size.first().map_or(1280, |x| *x as u32).clamp(64, 4096) / 2 * 2, size.get(1).map_or(720, |x| *x as u32).clamp(64, 4096) / 2 * 2);
    let (fps, from) = (args::f(a, "fps", 24.0).clamp(1.0, 120.0), args::f(a, "from", 0.0));
    let (spp, shutter) = (args::u(a, "spp", 48).clamp(1, 4096), args::f(a, "shutter", 0.5).clamp(0.0, 1.0));
    if crate::style::flat(&a["style"]) {
        let eyes = Eyes::read(a)?;
        let many = (eyes.0.len() - 1).max(1);
        let mut cast = Cast::new(st, a)?;
        cast.dress(&(0..=many).map(|f| eyes.at(f as f32)).collect::<Vec<Camera>>(), h);
        return crate::style::reel::shoot(cast, set, a, &crate::style::reel::Take { size: (w, h), many, fps, from, eye: &|q| eyes.at(q) });
    }
    let Open { mut look, eyes, device, fallback } = open(st, set, view.is_none(), a, (w, h), true)?;
    let n = (eyes.0.len() - 1).max(1);
    let cast = &look.cast;
    let names = cast.ids.clone();
    let still = st.plumes.is_empty() && eyes.still() && !cast.moving() && look.lit.idle() && !(look.set.fog.on() && look.set.fog.wind != [0.0; 3]);
    let steps = if !still && shutter > 0.0 { args::u(a, "steps", 4).clamp(1, 16).min(spp) } else { 1 };
    let mut out = Out { enc: Enc::new(&path, w, h, fps, 12, false)?, hdr: if args::b(a, "hdr", false) { Some(Enc::new(&path.with_extension("hdr.mp4"), w, h, fps, 12, true)?) } else { None }, watch: Watch::new(cast, &args::strs(a, "subject"), fps), auto: a["meter"].as_f64().map(|x| x as f32), strength: args::f(a, "denoise", 0.6), picks: [n / 12, n / 2, n - 1 - n / 12], thumbs: Vec::new(), size: (w, h), cost: [0.0; 4], wide: args::u(a, "thumb", 384), style: a["style"].clone() };
    let (mut resumed, mut ended) = (0usize, None);
    let fur = crate::fur_cast::tell(&cast.worn, &cast.ids);
    if still {
        let cam = eyes.at(0.0);
        let fr = look.frame(&[(from, cam)], spp * 4, 1, 0)?;
        let one = look.keep(fr, (from, cam), view.as_ref(), (true, 1))?;
        let px = out.paint(&[&one], 0, &mut look)?;
        #[cfg(not(target_arch = "wasm32"))]
        (0..n).try_for_each(|i| out.put(i, &px))?;
        #[cfg(target_arch = "wasm32")]
        {
            out.enc.repeat(&px.0, n as u32)?;
            out.thumbs = vec![thumb(&px.0, w, h, out.wide); 3];
        }
    } else {
        let reach = if out.strength > 0.0 { 2usize } else { 0 };
        let roll = crate::reel_keep::Roll::open(st, mark, a, (w, h));
        let (mut ring, mut next): (VecDeque<Kept>, usize) = (VecDeque::new(), 0);
        for i in 0..roll.as_ref().map_or(0, |r| r.have(n)) {
            let Some(px) = roll.as_ref().and_then(|r| r.get(i)) else { break };
            out.put(i, &(px, Vec::new()))?;
            next = i + 1;
        }
        resumed = next;
        if let Some([s, m]) = roll.as_ref().filter(|_| next > 0).and_then(|r| r.state()) {
            out.auto = Some(m);
            if let Rig::Fast(r) = &mut look.rig { r.scale = Some(s) }
        }
        for f in next.saturating_sub(reach)..if next >= n { 0 } else { n } {
            let steps = if steps > 1 { look.cast.travel((from + f as f32 / fps, &eyes.at(f as f32)), (from + (f as f32 + shutter) / fps, &eyes.at(f as f32 + shutter)), w, h).div_ceil(3).clamp(steps, spp.min(24).max(steps)) } else { 1 };
            look.cast.open = shutter / fps / steps as f32;
            let list: Vec<(f32, Camera)> = (0..steps).map(|k| {
                let q = f as f32 + shutter * ((k + steps / 2) % steps) as f32 / steps as f32;
                (from + q / fps, eyes.at(q))
            }).collect();
            let t1 = Instant::now();
            let weight = if f == 0 && reach > 0 { OPENING } else { 1 };
            let fr = look.frame(&list, spp * weight, 1 + f as u32 * 7919, f % 5)?;
            out.cost[0] += t1.elapsed().as_secs_f64();
            let t1 = Instant::now();
            ring.push_back(look.keep(fr, list[0], view.as_ref(), (reach == 0, weight))?);
            out.cost[1] += t1.elapsed().as_secs_f64();
            let first = f + 1 - ring.len();
            let upto = if f + 1 == n { n } else { (f + 1).saturating_sub(reach) };
            while next < upto {
                let l: Vec<&Kept> = ring.iter().skip((next - first).saturating_sub(reach)).take(reach + 1 + (next - first).min(reach)).collect();
                let px = out.paint(&l, (next - first).min(reach), &mut look)?;
                out.put(next, &px)?;
                if let Some(r) = &roll { r.put(next, &px.0, [if let Rig::Fast(r) = &look.rig { r.scale.unwrap_or(1.0) } else { 1.0 }, out.auto.unwrap_or(1.0)]) }
                next += 1;
            }
            (first..next.saturating_sub(reach)).for_each(|_| drop(ring.pop_front()));
        }
        ended = roll;
    }
    let issues = out.watch.tell(&names);
    out.enc.end()?;
    if let Some(r) = ended { r.done() }
    if let Some(h) = out.hdr {
        h.end()?;
    }
    let (tw, th) = (out.thumbs[0].w, out.thumbs[0].h);
    let mut strip = Tex::new(tw * 3 + 8, th, true);
    strip.px.fill(255);
    out.thumbs.iter().take(3).enumerate().for_each(|(i, t)| paste(&mut strip, t, i as u32 * (tw + 4), 0));
    let pic = path.with_extension("png");
    crate::cmd_io::save_png(&pic, &strip)?;
    let mut v = json!({"path": path.display().to_string(), "passes": [pic.display().to_string()], "device": device, "compile": crate::gpu::spent() - was, "frames": n, "secs": n as f32 / fps, "spp": spp, "issues": issues, "shown": out.watch.shown.iter().filter_map(|i| names.get(*i as usize - 1)).collect::<Vec<_>>(), "smart": matches!(&look.rig, Rig::Fast(r) if r.film.as_ref().is_some_and(|f| f.smart())), "cost": out.cost.iter().chain(&look.took).map(|x| (x * 10.0).round() / 10.0).collect::<Vec<f64>>(), "ms": t0.elapsed().as_millis() as u64});
    if !look.cast.worn.is_empty() {
        v["fur"] = fur;
    }
    if args::b(a, "hdr", false) {
        v["passes"] = json!([pic.display().to_string(), path.with_extension("hdr.mp4").display().to_string()]);
    }
    if resumed > 0 {
        v["resumed"] = json!(resumed);
    }
    if let Some(f) = fallback {
        v["fallback"] = json!(f);
    }
    Ok(v)
}
