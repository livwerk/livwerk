use crate::args;
use crate::par::rows;
use crate::pool::{FAST, Water, two, uneven};
use crate::pour::Flowing;
use crate::ray::Bvh;
use crate::reel_cast::Tri;
use crate::scene::RScene;
use crate::spray::{Drop, Spray};
use crate::stage::{Obj, Stage, stage};
use crate::tide::{Swell, Tide};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, FogVol, mat::Pool};
use std::sync::{Arc, Mutex, OnceLock};

const SIDE: usize = 384;
const DEEP: f32 = 30.0;
const MIST: usize = 20;
const EACH: usize = 46;

#[derive(Clone, Copy)]
struct Crag {
    p: V3,
    out: [f32; 2],
    steep: f32,
}

struct Coast {
    lo: [f32; 2],
    cell: f32,
    at: Vec<[f32; 4]>,
    crags: Vec<Crag>,
}

pub struct Sea {
    level: f32,
    look: Pool,
    absorb: V3,
    tide: Tide,
    form: [f32; 3],
    grid: [usize; 2],
    plain: Obj,
    coast: OnceLock<Option<Coast>>,
    last: Mutex<Option<(f32, Arc<Swell>)>>,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (f, g) = (x - i, y - j);
    let (u, v) = (f * f * (3.0 - 2.0 * f), g * g * (3.0 - 2.0 * g));
    let h = |a: f32, b: f32| { let s = ((a * 127.1 + b * 311.7) as f64).sin() * 43758.5453; (s - s.floor()) as f32 };
    lerp1(lerp1(h(i, j), h(i + 1.0, j), u), lerp1(h(i, j + 1.0), h(i + 1.0, j + 1.0), u), v)
}

fn lerp1(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn dice(i: f32, k: f32) -> f32 {
    let s = ((i * 12.9898 + k * 78.233) as f64).sin() * 43758.5453;
    (s - s.floor()) as f32
}

impl Coast {
    fn of(sc: &RScene, own: &[usize], level: f32) -> Option<Coast> {
        let s = &sc.soup;
        let all: Vec<[V3; 3]> = (0..s.pos.len()).filter(|t| !own.contains(&(s.obj[*t] as usize)) && !sc.sc.mats[s.mat[*t] as usize].two_sided).map(|t| s.pos[t]).collect();
        let (lo, hi) = all.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        if all.is_empty() || lo[1] > level || hi[1] < level {
            return None;
        }
        let wide = (hi[0] - lo[0]).max(hi[2] - lo[2]).min(900.0) * 1.3 + 8.0;
        let cell = wide / (SIDE - 1) as f32;
        let low = [(lo[0] + hi[0] - wide) * 0.5, (lo[2] + hi[2] - wide) * 0.5];
        let bvh = Bvh::build(&all);
        let high: Vec<f32> = rows(SIDE as u32, &|j| (0..SIDE).map(|i| bvh.hit([low[0] + cell * i as f32, hi[1] + 1.0, low[1] + cell * j as f32], [0.0, -1.0, 0.0], 0.0, 1e5).map_or(-DEEP, |h| (hi[1] + 1.0 - h.t - level).max(-DEEP))).collect::<Vec<f32>>()).concat();
        let mut near = vec![usize::MAX; SIDE * SIDE];
        for i in SIDE..SIDE * (SIDE - 1) {
            if [i - 1, i + 1, i - SIDE, i + SIDE].iter().any(|k| (high[*k] > 0.0) != (high[i] > 0.0)) {
                near[i] = i;
            }
        }
        let far = |i: usize, j: usize| (i % SIDE).abs_diff(j % SIDE).pow(2) + (i / SIDE).abs_diff(j / SIDE).pow(2);
        let mut jump = SIDE / 2;
        while jump > 0 {
            let was = near.clone();
            near = rows(SIDE as u32, &|z| (0..SIDE).map(|x| {
                let i = z as usize * SIDE + x;
                (0..9).filter_map(|k| {
                    let (a, b) = (x as i64 + (k % 3 - 1) * jump as i64, z as i64 + (k / 3 - 1) * jump as i64);
                    (a >= 0 && b >= 0 && a < SIDE as i64 && b < SIDE as i64).then(|| was[b as usize * SIDE + a as usize]).filter(|s| *s != usize::MAX)
                }).min_by_key(|s| far(i, *s)).unwrap_or(usize::MAX)
            }).collect::<Vec<usize>>()).concat();
            jump /= 2;
        }
        let at: Vec<[f32; 4]> = (0..SIDE * SIDE).map(|i| {
            if near[i] == usize::MAX {
                return [high[i], 1e4, 0.0, 0.0];
            }
            let side = if high[i] > 0.0 { -1.0 } else { 1.0 };
            let (x, z) = ((near[i] % SIDE) as f32 - (i % SIDE) as f32, (near[i] / SIDE) as f32 - (i / SIDE) as f32);
            let long = fm::sqrtf(x * x + z * z).max(1e-6);
            [high[i], long.max(0.0) * cell * side, x / long * side, z / long * side]
        }).collect();
        let reach = ((3.0 / cell) as usize).max(2);
        let mut crags: Vec<Crag> = (reach..SIDE - reach).step_by(2).flat_map(|z| (reach..SIDE - reach).step_by(2).map(move |x| z * SIDE + x)).filter(|i| near[*i] == *i).filter_map(|i| {
            let k = 1.0 / (2.0 * reach as f32 * cell);
            let g = [(high[i + reach] - high[i - reach]) * k, (high[i + reach * SIDE] - high[i - reach * SIDE]) * k];
            let steep = fm::sqrtf(g[0] * g[0] + g[1] * g[1]);
            (steep >= 0.7).then(|| Crag { p: [low[0] + (i % SIDE) as f32 * cell, level, low[1] + (i / SIDE) as f32 * cell], out: [-g[0] / steep, -g[1] / steep], steep })
        }).collect();
        let keep = crags.len().div_ceil(260).max(1);
        crags = crags.into_iter().step_by(keep).collect();
        Some(Coast { lo: low, cell, at, crags })
    }

    fn read(&self, x: f32, z: f32) -> [f32; 4] {
        let (u, v) = ((x - self.lo[0]) / self.cell, (z - self.lo[1]) / self.cell);
        let edge = u.min(v).min((SIDE - 1) as f32 - u).min((SIDE - 1) as f32 - v);
        if edge <= 0.0 {
            return [-DEEP, 1e4, 0.0, 0.0];
        }
        let (i, j) = ((u as usize).min(SIDE - 2), (v as usize).min(SIDE - 2));
        let (fx, fz) = (u - i as f32, v - j as f32);
        let c = j * SIDE + i;
        let m: [f32; 4] = std::array::from_fn(|k| lerp1(lerp1(self.at[c][k], self.at[c + 1][k], fx), lerp1(self.at[c + SIDE][k], self.at[c + SIDE + 1][k], fx), fz));
        let k = smooth(0.0, SIDE as f32 * 0.06, edge);
        [lerp1(-DEEP, m[0], k), lerp1(1e3, m[1], k), m[2] * k, m[3] * k]
    }
}

struct Roll {
    up: f32,
    foam: f32,
    crest: f32,
    over: f32,
}

impl Sea {
    fn swell(&self, t: f32) -> Arc<Swell> {
        let mut l = self.last.lock().unwrap_or_else(|e| e.into_inner());
        match &*l {
            Some((at, s)) if *at == t => s.clone(),
            _ => {
                let s = Arc::new(self.tide.at(t + 20.0));
                *l = Some((t, s.clone()));
                s
            }
        }
    }

    fn roll(&self, x: f32, z: f32, c: [f32; 4], t: f32) -> Roll {
        let [high, long, beat] = self.form;
        let d = c[1];
        if d > long * 4.0 || d < -long * 0.8 {
            return Roll { up: 0.0, foam: 0.0, crest: 0.0, over: 0.0 };
        }
        let along = -c[3] * x + c[2] * z;
        let wave = noise(x * 0.055 + t * 0.03, z * 0.055);
        let run = d / long + t / beat + (noise(x * 0.021 + 7.3, z * 0.021 + 7.3) - 0.5) * 1.3;
        let (s, id) = (run - run.floor() - 0.5, run.floor());
        let strong = high * (0.35 + 0.9 * noise(along * 0.03 + id * 3.7, id * 1.9)) * (0.6 + 0.6 * wave);
        let grow = smooth(long * 3.6, long * 1.3, d) * smooth(-long * 0.1, long * 0.5, d);
        let wide = if s < 0.0 { lerp1(0.11, 0.06, smooth(long * 2.0, long * 0.8, d)) } else { 0.17 };
        let crest = (-s * s / (wide * wide)).exp();
        let broke = smooth(long * 1.9, long * 0.7, d);
        let torn = noise(along * 0.45, d * 0.16 + t * 0.3) * 0.6 + noise(along * 1.3 + id, d * 0.5 + id) * 0.4;
        let trail = smooth(-0.02, 0.06, s) * (-s.max(0.0) * lerp1(7.0, 2.6, torn)).exp() * broke;
        let lip = smooth(0.8, 0.97, crest) * smooth(long * 2.4, long * 1.3, d) * smooth(0.15, 0.5, torn + strong * 0.12);
        let over = broke * strong * smooth(0.5, 1.0, crest) * if s < 0.0 { 1.0 } else { 0.5 };
        Roll { up: strong * grow * crest - over * 0.22 * smooth(0.02, -0.05, s), foam: (trail * (0.55 + torn * 0.8) + lip).clamp(0.0, 1.0) * smooth(-long * 0.8, 0.0, d + long * 0.35), crest: crest * grow, over }
    }

    fn point(&self, sw: &Swell, [x, z]: [f32; 2], gap: f32, t: f32) -> (V3, f32) {
        let c = self.coast.get().and_then(|c| c.as_ref()).map_or([-DEEP, 1e4, 0.0, 0.0], |c| c.read(x, z));
        let [high, long, beat] = self.form;
        let deep = -c[0];
        let calm = smooth(0.05, (high * 1.6).max(0.6), deep) * 0.92 + 0.08 * smooth(-0.1, 0.2, deep);
        let (o, r) = (sw.sample(x, z, gap), self.roll(x, z, c, t));
        let wash = (fm::sinf(t * 2.0 * fm::PIF / beat) * 0.5 + 0.5) * high * 0.22 * smooth(long * 0.6, -long * 0.3, c[1]);
        let lean = r.crest * high * 0.55 + r.over * 0.75;
        let y = o[1] * calm + r.up + wash;
        let foamy = self.look.foam;
        let edge = smooth(0.55, 0.0, y - c[0]) * smooth(-0.3, 0.04, y - c[0]) * if c[1] < long * 1.5 { 1.0 } else { 0.0 };
        ([x + o[0] * calm + c[2] * lean, self.level + y, z + o[2] * calm + c[3] * lean], (o[3] * foamy * calm).max(r.foam * (foamy * 2.0).min(1.2)).max(edge * 0.85).clamp(0.0, 1.0))
    }

    fn spots(&self, cam: Option<(&Camera, f32)>) -> Vec<([f32; 2], f32)> {
        let [gx, gz] = self.grid;
        let (o, head, half) = cam.map_or(([0.0; 2], 0.0, fm::PIF), |(c, aspect)| ([c.pos[0], c.pos[2]], fm::atan2f(c.fwd[0], c.fwd[2]), (fm::atan2f(c.tan_half * aspect, 1.0) + 0.16 + c.fwd[1].abs() * 1.6).min(fm::PIF * 0.9)));
        let turn = |i: usize| {
            let q = i as f32 / gx as f32;
            if cam.is_none() { (2.0 * q - 1.0) * fm::PIF } else if q < 0.1 { -fm::PIF + (fm::PIF - half) * q / 0.1 } else if q > 0.9 { half + (fm::PIF - half) * (q - 0.9) / 0.1 } else { -half + 2.0 * half * (q - 0.1) / 0.8 }
        };
        let grow = (9000f32 / 0.25).ln() / (gz - 1) as f32;
        (0..=gz).flat_map(|j| {
            let r = if j == 0 { 0.0 } else { 0.25 * ((j - 1) as f32 * grow).exp() };
            (0..=gx).map(move |i| {
                let a = turn(i) + head;
                let step = (turn((i + 1).min(gx)) - turn(i.max(1) - 1)) * 0.5;
                ([o[0] + fm::sinf(a) * r, o[1] + fm::cosf(a) * r], (r * step).max(r * grow).max(0.02))
            })
        }).collect()
    }

    fn mesh(&self, mat: &str) -> engine_core_mesh::Mesh {
        let mut m = engine_core_mesh::Mesh::new();
        let k = m.mat(mat);
        self.spots(None).iter().for_each(|(p, _)| drop(m.push([p[0], self.level, p[1]], Y, *p, [255; 4])));
        let wide = self.grid[0] as u32 + 1;
        for a in (0..self.grid[1] as u32).flat_map(|j| (0..wide - 1).map(move |i| j * wide + i)) {
            m.idx.extend([a, a + wide, a + 1, a + 1, a + wide, a + wide + 1]);
            m.tri_mat.extend([k, k]);
        }
        m
    }

    fn hits(&self, c: &Crag, t: f32) -> (f32, f32, f32) {
        let [high, _, beat] = self.form;
        let run = t / beat + (noise(c.p[0] * 0.021 + 7.3, c.p[2] * 0.021 + 7.3) - 0.5) * 1.3 - 0.45;
        let id = run.floor();
        let strong = high * (0.35 + 0.9 * noise((c.p[0] + c.p[2]) * 0.021 + id * 3.7, id * 1.9));
        let local = noise(c.p[0] * 0.37 + id * 5.3, c.p[2] * 0.37 + id * 5.3);
        ((run - id) * beat, strong, fm::sqrtf(strong.max(0.05) * c.steep.clamp(0.7, 1.8)) * (0.65 + 1.5 * local * local))
    }

    fn crags(&self) -> &[Crag] {
        self.coast.get().and_then(|c| c.as_ref()).map_or(&[], |c| &c.crags)
    }
}

impl Water for Sea {
    fn look(&self) -> (Pool, V3) {
        (self.look, self.absorb)
    }

    fn settle(&self, sc: &RScene, own: &[usize]) {
        self.coast.get_or_init(|| Coast::of(sc, own, self.level));
    }

    fn skin(&self, t: f32, cam: Option<(&Camera, f32)>) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        let (sw, spots, wide) = (self.swell(t), self.spots(cam), self.grid[0] + 1);
        let all: Vec<(V3, f32)> = rows(self.grid[1] as u32 + 1, &|j| spots[j as usize * wide..(j as usize + 1) * wide].iter().map(|(p, gap)| self.point(&sw, *p, *gap, t)).collect::<Vec<_>>()).concat();
        let last = self.grid[1];
        let speed = two(0.55, 0.5);
        rows(last as u32 + 1, &|j| (0..wide).map(|i| {
            let j = j as usize;
            let at = |i: usize, j: usize| all[j * wide + i].0;
            let n = norm_or(cross(sub(at(i, (j + 1).min(last)), at(i, j.max(1) - 1)), sub(at((i + 1).min(wide - 1), j), at(i.max(1) - 1, j))), Y);
            let n = if j == 0 { Y } else { n };
            let (p, foam) = all[j * wide + i];
            ([p[0], p[1], p[2], speed], [n[0], n[1], n[2], uneven(foam, 0.5)])
        }).collect::<Vec<_>>()).into_iter().flatten().unzip()
    }

    fn mist(&self, t: f32, eye: V3) -> Vec<FogVol> {
        let mut l: Vec<(f32, FogVol)> = self.crags().iter().step_by(3).filter_map(|c| {
            let (age, strong, power) = self.hits(c, t);
            let (k, life) = (age / (1.4 + 0.9 * power), fade(age, 1.4 + 0.9 * power));
            (strong > 0.25 && k < 1.0 && life > 0.0).then(|| {
                let size = (1.1 + 2.8 * k) * (0.5 + 0.6 * power);
                let p = [c.p[0] + c.out[0] * (0.5 + age * 1.2), c.p[1] + size * 0.5 + power * 1.3 * k, c.p[2] + c.out[1] * (0.5 + age * 1.2)];
                let far = len(sub(p, eye)).max(4.0);
                (size * size * life / far, FogVol { at: p, size: [size * 1.5, size, size * 1.5], density: 0.2 * life * power.min(1.6) / size, color: [0.9, 0.93, 0.95], wisp: 0.7 })
            })
        }).collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0));
        let none = FogVol { at: [0.0, self.level - 500.0, 0.0], size: [0.1; 3], density: 0.0, color: [0.0; 3], wisp: 0.0 };
        l.into_iter().map(|x| x.1).chain(std::iter::repeat(none)).take(MIST).collect()
    }

    fn plain(&self) -> Option<Obj> {
        Some(self.plain.clone())
    }

    fn level(&self) -> Option<f32> {
        Some(self.level)
    }
}

fn fade(age: f32, life: f32) -> f32 {
    smooth(0.0, 0.25, age) * (1.0 - (age / life).min(1.0))
}

pub struct Dash(Arc<Sea>);

impl Flowing for Dash {
    fn place(&self, t: f32, open: f32, first: u32, sink: V3) -> Vec<Tri> {
        let sea = &self.0;
        let drops: Vec<Drop> = rows(sea.crags().len().div_ceil(16) as u32, &|b| sea.crags().iter().skip(b as usize * 16).take(16).flat_map(|c| {
            let (age, strong, power) = sea.hits(c, t);
            (0..if strong > 0.25 { EACH } else { 0 }).filter_map(move |k| {
                let r = |n: f32| dice(k as f32 + n * 17.0, c.p[0] + c.p[2] * n);
                let (a, e, fan) = (r(1.0), r(2.0), (r(3.0) - 0.5) * 2.0);
                let s = age - a * 0.5;
                let side = [-c.out[1], c.out[0]];
                let v = [(c.out[0] * (0.5 + 2.1 * a) + side[0] * fan * 1.7) * power, (2.0 + 4.0 * e) * power, (c.out[1] * (0.5 + 2.1 * a) + side[1] * fan * 1.7) * power];
                let p = [c.p[0] + side[0] * fan * 1.5, c.p[1], c.p[2] + side[1] * fan * 1.5];
                let d = Drop::throw(t - s, p, v, (0.012 + 0.05 * r(4.0).powi(3)) * (0.6 + 0.4 * power), 0.1, sea.level - 0.3);
                (s > 0.0 && t < d.to).then_some(d)
            })
        }).collect::<Vec<_>>()).concat();
        let all = EACH * sea.crags().len().max(1);
        Spray::new(drops, [all / 12, all - all / 12]).place(t, open, first, sink)
    }
}

pub fn rest(st: &mut Stage, name: &str) -> bool {
    let Some(o) = st.pools.get(name).and_then(|p| p.plain()) else { return false };
    st.pools.remove(name);
    let own = format!("{name}~spray");
    st.sprays.remove(&own);
    st.objs.remove(&own);
    st.objs.insert(name.to_string(), o);
    true
}

pub fn register(reg: &mut Registry) {
    reg.command("sim.sea", "出图前把海换成会动的细网格:起浪、起泡、近岸卷浪、撞礁的水花(air 的 sea 用的);off 换回原来的", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        if args::b(a, "off", false) {
            return Ok(json!({"off": rest(st, &id)}));
        }
        let (s, w) = (&a["air"]["sea"], &a["air"]["wind"]);
        let waves: Vec<[f64; 3]> = s["waves"].as_array().into_iter().flatten().map(|w| [0, 1, 2].map(|k| w[k].as_f64().unwrap_or(0.0))).collect();
        if waves.is_empty() {
            return Err(args::bad("air", "has no sea", &Value::Null));
        }
        let level = args::f(s, "level", 0.0);
        let tide = Tide::new(&waves, w["speed"].as_f64().unwrap_or(6.0), (w["from"].as_f64().unwrap_or(250.0) + 180.0).to_radians(), args::f(s, "chop", 0.8), args::f(s, "foam", 0.5));
        let tint = args::v3(s, "tint", [0.0, 0.05, 0.07])?.map(|c| c.max(1e-4));
        let top = tint[0].max(tint[1]).max(tint[2]).max(0.02);
        let absorb = tint.map(|c| ((1.0 - c / top) * 1.5 + 0.35) / args::f(s, "clarity", 6.0).max(0.05));
        let look = Pool { scatter: [0, 1, 2].map(|k| absorb[k] * (tint[k] / top * 0.2 + tint[k] * 0.6)), foam: args::f(s, "foam", 0.5), ripple: 1.5, level, reach: tide.high + 0.6, port: 0.05, way: 10.0, white: 0.0, strand: 0.36, thread: 0.0, veil: 0.35, crumb: 0.0, gloom: 1.0, rim: 0.0, span: 5.0 };
        let high = tide.high;
        let plain = st.obj(&id)?.clone();
        let mat = plain.mesh.mats.first().cloned().unwrap_or_else(|| "sea".into());
        let sea = Arc::new(Sea { level, look, absorb, form: [high, 7.0 + high * 4.0, 4.2 + high * 1.6], grid: if args::b(a, "fine", true) { [720, 400] } else { [320, 200] }, plain, tide, coast: OnceLock::new(), last: Mutex::new(None) });
        let own = format!("{id}~spray");
        let mut m = engine_core_mesh::Mesh::new();
        let k = m.mat(args::s(a, "drops", "sea spray"));
        let tris = Spray::new(Vec::new(), [EACH * 260 / 12, EACH * 260 - EACH * 260 / 12]).tris();
        for _ in 0..tris {
            let b = m.pos.len() as u32;
            (0..3).for_each(|_| drop(m.push([0.0, level - 500.0, 0.0], Y, [0.0; 2], [255; 4])));
            m.idx.extend([b, b + 1, b + 2]);
            m.tri_mat.push(k);
        }
        st.objs.insert(id.clone(), Obj::new(sea.mesh(&mat)));
        st.objs.insert(own.clone(), Obj::new(m));
        st.sprays.insert(own.clone(), Arc::new(Dash(sea.clone())));
        st.pools.insert(id, sea);
        Ok(json!({"high": high, "spray": own}))
    }).open().inner();
}
