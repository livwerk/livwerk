use crate::args;
use crate::stage::{Stage, Tex};
use crate::stock_bed::{self, Bed};
use crate::stock_rock;
use crate::stock_stone::{Spec, Stone};
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::sync::{Arc, Mutex};

const PAD: usize = 4;

pub enum Rock {
    Vein(Stone),
    Bed(Bed),
    Grain(stock_rock::Rock),
}

impl Rock {
    pub fn at(&self, q: V3, face: V3, px: f32) -> (V3, f32, f32) {
        match self {
            Rock::Vein(s) => (s.at(q, face, px).0, 0.0, 0.0),
            Rock::Bed(b) => b.at(q, face, px),
            Rock::Grain(r) => r.at(q, face, px),
        }
    }

    pub fn color(&self) -> V3 {
        match self { Rock::Vein(s) => s.spec.color, Rock::Bed(b) => b.spec.color, Rock::Grain(r) => r.spec.color }
    }
}

static HELD: Mutex<Vec<(String, Arc<Rock>)>> = Mutex::new(Vec::new());

struct Way {
    from: V3,
    axes: [V3; 3],
    at: V3,
    to: [V3; 3],
    tile: [f32; 2],
}

impl Way {
    fn local(&self, p: V3) -> V3 {
        let r = sub(p, self.from);
        self.axes.map(|a| dot(r, a))
    }

    fn stock(&self, l: V3) -> V3 {
        if self.tile[0] <= 0.0 || self.tile[1] <= 0.0 {
            return (0..3).fold(self.at, |q, k| madd(q, self.to[k], l[k]));
        }
        let i = [0, 1].map(|k| (l[k] / self.tile[k]).floor());
        let roll = |k: i32| (engine_core_mesh::noise::hash3(i[0] as i32, i[1] as i32, k, 77) >> 8) as f32 / 16_777_216.0;
        let turn = if roll(1) < 0.5 { 1.0 } else { -1.0 };
        let m = [0, 1].map(|k| (l[k] - (i[k] + 0.5) * self.tile[k]) * turn);
        let far = [2.0 * (roll(2) - 0.5), 1.4 * (roll(3) - 0.5), 0.7 * (roll(4) - 0.5)];
        let l = [m[0] + far[0], m[1] + far[1], l[2] + far[2]];
        (0..3).fold(self.at, |q, k| madd(q, self.to[k], l[k]))
    }
}

struct Chart {
    ob: usize,
    way: usize,
    axis: usize,
    sign: f32,
    off: f32,
    tris: Vec<(u32, [V2; 3])>,
    lo: V2,
    hi: V2,
    spot: [usize; 2],
    turn: bool,
    full_back: bool,
}

impl Chart {
    fn step(&self, mm: f32) -> f32 {
        if !self.full_back && self.axis == 2 && self.sign < 0.0 { mm * 6.0 } else { mm }
    }

    fn size(&self, mm: f32) -> [usize; 2] {
        let mm = self.step(mm);
        let s = [0, 1].map(|k| ((self.hi[k] - self.lo[k]) / mm).ceil() as usize + PAD * 2 + 1);
        if self.turn { [s[1], s[0]] } else { s }
    }
}

fn spec(a: &Value) -> Result<Spec, ApiError> {
    let c = |k: &str, d: V3| args::color(a, k, [d[0], d[1], d[2], 1.0]).map(|c| [c[0], c[1], c[2]]);
    Ok(Spec { seed: args::u(a, "seed", 1), size: args::v3(a, "size", [6.0, 3.4, 1.0])?, color: c("color", [0.8; 3])?, cloud: c("cloud", [0.7; 3])?, dye: c("dye", [0.2; 3])?, rust: c("rust", [0.3, 0.2, 0.1])?, lie: args::v3(a, "lie", X)?, fan: args::f(a, "fan", 25.0), gap: args::f(a, "gap", 400.0).max(5.0), vein: args::f(a, "vein", 12.0), thread: args::f(a, "thread", 1.6), strands: args::u(a, "strands", 3).min(8), twigs: args::f(a, "twigs", 20.0), hairs: args::f(a, "hairs", 60.0), murk: args::f(a, "murk", 0.5), grit: args::f(a, "grit", 0.02), net: args::f(a, "net", 0.0).clamp(0.0, 1.0), shard: args::f(a, "shard", 90.0).max(4.0), mist: c("mist", [0.4; 3])?, fill: args::f(a, "fill", 0.0).clamp(0.0, 1.0) })
}

fn bed(a: &Value) -> Result<stock_bed::Spec, ApiError> {
    let c = |k: &str, d: V3| args::color(a, k, [d[0], d[1], d[2], 1.0]).map(|c| [c[0], c[1], c[2]]);
    Ok(stock_bed::Spec { seed: args::u(a, "seed", 1), size: args::v3(a, "size", [6.0, 3.4, 1.0])?, color: c("color", [0.6; 3])?, mud: c("mud", [0.4; 3])?, pale: c("pale", [0.7; 3])?, lie: args::v3(a, "lie", Y)?, band: args::f(a, "band", 9.0).max(0.6), contrast: args::f(a, "contrast", 0.5), wave: args::f(a, "wave", 14.0), pore: args::f(a, "pore", 14.0).max(1.0), holes: args::f(a, "holes", 0.5).clamp(0.0, 1.5), fill: args::f(a, "fill", 0.0).clamp(0.0, 1.0), grit: args::f(a, "grit", 0.05) })
}

pub fn stone(a: &Value) -> Result<Arc<Rock>, ApiError> {
    let key = a.to_string();
    let mut held = HELD.lock().map_err(|_| ApiError::new("internal", "The stock cache is damaged"))?;
    if let Some(x) = held.iter().find(|x| x.0 == key) {
        return Ok(x.1.clone());
    }
    let s = Arc::new(if a["grain"].is_number() { Rock::Grain(stock_rock::Rock::new(stock_rock::read(a)?)) } else if a["band"].is_number() { Rock::Bed(Bed::new(bed(a)?)) } else { Rock::Vein(Stone::new(spec(a)?)) });
    held.push((key, s.clone()));
    Ok(s)
}

pub fn shelve(sizes: &[[usize; 2]], most: usize) -> Option<([usize; 2], Vec<[usize; 2]>)> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|i| (usize::MAX - sizes[*i][1], usize::MAX - sizes[*i][0], *i));
    let mut best: Option<([usize; 2], Vec<[usize; 2]>)> = None;
    for wide in [512usize, 1024, 2048, 4096, 8192].into_iter().filter(|w| *w <= most) {
        let mut shelves: Vec<[usize; 3]> = Vec::new();
        let (mut top, mut spots, mut fits) = (0, vec![[0; 2]; sizes.len()], true);
        for i in &order {
            let [w, h] = sizes[*i];
            if w > wide {
                fits = false;
                break;
            }
            match shelves.iter_mut().filter(|s| s[2] >= h && wide - s[0] >= w).min_by_key(|s| s[2] - h) {
                Some(s) => { spots[*i] = [s[0], s[1]]; s[0] += w }
                None => { spots[*i] = [0, top]; shelves.push([w, top, h]); top += h }
            }
        }
        let step = 4 * (wide.max(top) / 256).next_power_of_two().max(1);
        let high = top.div_ceil(step) * step;
        if fits && high <= most && best.as_ref().is_none_or(|b| wide * high < b.0[0] * b.0[1]) {
            best = Some(([wide, high], spots));
        }
    }
    best
}

fn place(charts: &mut [Chart], mm: f32, most: usize) -> Option<[usize; 2]> {
    charts.iter_mut().for_each(|c| c.turn = c.hi[1] - c.lo[1] > c.hi[0] - c.lo[0]);
    let (size, spots) = shelve(&charts.iter().map(|c| c.size(mm)).collect::<Vec<_>>(), most)?;
    charts.iter_mut().zip(spots).for_each(|(c, s)| c.spot = s);
    Some(size)
}

pub fn cut(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let made = stone(&a["stock"])?;
    let full_back = args::b(a, "fullBack", false);
    let most = args::u(a, "most", 8192) as usize;
    let (mut ids, mut ways): (Vec<String>, Vec<Way>) = (Vec::new(), Vec::new());
    let mut charts: Vec<Chart> = Vec::new();
    for p in a["pieces"].as_array().into_iter().flatten() {
        let three = |k: &str, d: [V3; 3]| -> Result<[V3; 3], ApiError> { let l = &p[k]; if l.is_null() { return Ok(d) } let one = |i: usize| args::v3(&json!({"v": l[i]}), "v", d[i]); Ok([one(0)?, one(1)?, one(2)?]) };
        ways.push(Way { from: args::v3(p, "from", [0.0; 3])?, axes: three("axes", [X, Y, Z])?, at: args::v3(p, "at", [0.0; 3])?, to: three("to", [X, Y, Z])?, tile: { let t = args::floats(p, "tile"); [t.first().copied().unwrap_or(0.0), t.get(1).copied().unwrap_or(0.0)] } });
        let way = ways.len() - 1;
        for name in args::strs(p, "ids") {
            let o = st.obj(&name)?;
            ids.push(name.clone());
            for t in 0..o.mesh.nt() {
                let l = o.mesh.tri_pos(t).map(|q| ways[way].local(o.xf.point(q)));
                let n = cross(sub(l[1], l[0]), sub(l[2], l[0]));
                let k = (0..3).max_by(|x, y| n[*x].abs().total_cmp(&n[*y].abs())).unwrap_or(0);
                let (s, off, i, j) = (if n[k] < 0.0 { -1.0 } else { 1.0 }, l.iter().map(|q| q[k]).fold(f32::MIN, |m, x| m.max(x * if n[k] < 0.0 { -1.0 } else { 1.0 })), (k + 1) % 3, (k + 2) % 3);
                let uv = l.map(|q| [q[i], q[j]]);
                let c = match charts.iter_mut().find(|c| c.ob == ids.len() - 1 && c.axis == k && c.sign == s && (c.off - off).abs() < 0.006) {
                    Some(c) => c,
                    None => {
                        charts.push(Chart { ob: ids.len() - 1, way, axis: k, sign: s, off, tris: Vec::new(), lo: [f32::MAX; 2], hi: [f32::MIN; 2], spot: [0; 2], turn: false, full_back });
                        charts.last_mut().expect("刚放的")
                    }
                };
                c.off = c.off.max(off);
                uv.iter().for_each(|p| (0..2).for_each(|q| (c.lo[q], c.hi[q]) = (c.lo[q].min(p[q]), c.hi[q].max(p[q]))));
                c.tris.push((t as u32, uv));
            }
        }
    }
    if charts.is_empty() {
        return Err(ApiError::bad_args("No faces to cut"));
    }
    let asked = args::f(a, "mm", 1.0).max(0.05) / 1000.0;
    let mut mm = asked;
    let [w, h] = loop {
        match place(&mut charts, mm, most) {
            Some(s) => break s,
            None => mm *= 1.12,
        }
    };
    let mut out = Tex::new(w as u32, h as u32, true);
    let relief = !matches!(*made, Rock::Vein(_));
    let (mut bumps, mut data) = (Tex::new(if relief { w as u32 } else { 1 }, if relief { h as u32 } else { 1 }, false), Tex::new(if relief { w as u32 } else { 1 }, if relief { h as u32 } else { 1 }, false));
    bumps.px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[128, 128, 255, 255]));
    let smooth = args::f(a, "rough", 0.3);
    data.px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[(smooth * 255.0) as u8, 128, 255, 0]));
    let fill = made.color().map(crate::color::to_byte);
    out.px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[fill[0], fill[1], fill[2], 255]));
    let mut mean = ([0f64; 3], 0usize);
    for c in &charts {
        let way = &ways[c.way];
        let ([cw, ch], mm) = (c.size(mm), c.step(mm));
        let (i, j) = ((c.axis + 1) % 3, (c.axis + 2) % 3);
        let face = way.to[c.axis];
        let rows = engine_core_trace::par::rows(ch as u32, if cfg!(target_arch = "wasm32") { 0 } else { std::thread::available_parallelism().map_or(1, |n| n.get().min(96)) }, &|y| {
            let mut px = Vec::with_capacity(cw * 4);
            let mut more = Vec::new();
            let mut sum = [0f64; 3];
            for x in 0..cw {
                let g = [x as f32 - PAD as f32 + 0.5, y as f32 - PAD as f32 + 0.5];
                let g = if c.turn { [g[1], g[0]] } else { g };
                let mut l = [0.0; 3];
                (l[c.axis], l[i], l[j]) = (c.off * c.sign, c.lo[0] + g[0] * mm, c.lo[1] + g[1] * mm);
                let (col, lift, rough) = made.at(way.stock(l), face, mm);
                if relief {
                    more.push([lift, rough]);
                }
                (0..3).for_each(|k| sum[k] += col[k] as f64);
                px.extend([crate::color::to_byte(col[0]), crate::color::to_byte(col[1]), crate::color::to_byte(col[2]), 255]);
            }
            (px, sum, more)
        });
        if relief {
            let get = |x: usize, y: usize| rows[y.min(ch - 1)].2[x.min(cw - 1)];
            for y in 0..ch {
                for x in 0..cw {
                    let i = ((c.spot[1] + y) * w + c.spot[0] + x) * 4;
                    let e = norm([-(get(x + 1, y)[0] - get(x.saturating_sub(1), y)[0]) / (2.0 * mm), (get(x, y + 1)[0] - get(x, y.saturating_sub(1))[0]) / (2.0 * mm), 1.0]);
                    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    bumps.px[i..i + 3].copy_from_slice(&[b(e[0] * 0.5 + 0.5), b(e[1] * 0.5 + 0.5), b(e[2] * 0.5 + 0.5)]);
                    data.px[i] = b(smooth + get(x, y)[1]);
                    data.px[i + 2] = b(1.0 + (get(x, y)[0] / 0.004).max(-0.6));
                }
            }
        }
        for (y, (px, sum, _)) in rows.into_iter().enumerate() {
            let at = ((c.spot[1] + y) * w + c.spot[0]) * 4;
            out.px[at..at + px.len()].copy_from_slice(&px);
            (0..3).for_each(|k| mean.0[k] += sum[k]);
            mean.1 += cw;
        }
    }
    for (ob, name) in ids.iter().enumerate() {
        let o = st.obj_mut(name)?;
        let mut corner = vec![[[0.0; 2]; 3]; o.mesh.nt()];
        for c in charts.iter().filter(|c| c.ob == ob) {
            for (t, uv) in &c.tris {
                corner[*t as usize] = uv.map(|p| {
                    let g = [0, 1].map(|k| (p[k] - c.lo[k]) / c.step(mm) + PAD as f32);
                    let g = if c.turn { [g[1], g[0]] } else { g };
                    [(c.spot[0] as f32 + g[0]) / w as f32, (c.spot[1] as f32 + g[1]) / h as f32]
                });
            }
        }
        let all: Vec<u32> = (0..o.mesh.nt() as u32).collect();
        o.mesh = crate::cmd_uv::rebuild(&o.mesh, &all, &corner, false);
        o.mesh.mats = vec![id.clone()];
        o.mesh.tri_mat.iter_mut().for_each(|x| *x = 0);
    }
    st.texs.insert(format!("{id}.base"), Arc::new(out));
    let mut m = st.mat(&id);
    (m.base, m.base_tex, m.data_tex, m.normal_tex) = ([1.0; 4], Some(format!("{id}.base")), relief.then(|| format!("{id}.data")), relief.then(|| format!("{id}.normal")));
    if relief {
        st.texs.insert(format!("{id}.normal"), Arc::new(bumps));
        st.texs.insert(format!("{id}.data"), Arc::new(data));
        for k in ["surf.rough_map", "surf.normal", "surf.cavity"] {
            m.put(k, 1.0);
        }
    }
    st.mats.insert(id.clone(), m);
    st.tiles.insert(id.clone(), [1.0; 2]);
    Ok(json!({"id": id, "size": [w, h], "mm": mm * 1000.0, "asked": asked * 1000.0, "charts": charts.len(), "mean": mean.0.map(|x| x / mean.1.max(1) as f64)}))
}
