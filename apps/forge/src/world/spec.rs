use crate::args;
use crate::digest::{Hash, Sink};
use engine_api::{ApiError, Value};
use std::collections::BTreeMap;

pub type At = [u32; 3];

#[derive(Clone)]
pub struct Way {
    pub mat: String,
    pub water: bool,
    pub half: f32,
    pub list: Vec<Vec<[f32; 6]>>,
}

#[derive(Clone)]
pub struct Put {
    pub x: f32,
    pub z: f32,
    pub spin: f32,
    pub scale: f32,
    pub lean: f32,
    pub way: f32,
    pub sink: f32,
    pub follow: f32,
    pub y: Option<f32>,
}

#[derive(Clone)]
pub struct Spec {
    pub world: String,
    pub at: At,
    pub origin: [f32; 2],
    pub step: f32,
    pub n: usize,
    pub sea: Option<f32>,
    pub mat: String,
    pub texture: u32,
    pub empty: bool,
    pub h: Vec<f32>,
    pub c: Vec<u32>,
    pub ways: Vec<Way>,
    pub puts: BTreeMap<String, Vec<Put>>,
}

pub const FINE: f32 = 640.0;

impl Spec {
    pub fn read(v: &Value) -> Result<Spec, ApiError> {
        let num = |v: &Value| v.as_f64().unwrap_or(0.0);
        let at: At = core::array::from_fn(|k| v["at"][k].as_u64().unwrap_or(0) as u32);
        let b: [f64; 4] = core::array::from_fn(|k| num(&v["box"][k]));
        let mid = [(b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5];
        let n = v["n"].as_u64().unwrap_or(0) as usize;
        let empty = v["empty"] == true;
        let h: Vec<f32> = args::floats(v, "h");
        let c: Vec<u32> = v["c"].as_array().into_iter().flatten().map(|x| x.as_u64().unwrap_or(0) as u32).collect();
        if !empty && (n == 0 || h.len() != (n + 3) * (n + 3) || c.len() != (n + 1) * (n + 1)) {
            return Err(ApiError::bad_args("A world tile needs (n + 3)² heights and (n + 1)² colors"));
        }
        let ways = v["ways"].as_array().into_iter().flatten().map(|w| Way {
            mat: args::s(w, "mat", "").into(),
            water: args::b(w, "water", false),
            half: args::f(w, "half", 1.0),
            list: w["list"].as_array().into_iter().flatten().map(|l| l.as_array().into_iter().flatten().map(|p| {
                let q: [f64; 6] = core::array::from_fn(|k| num(&p[k]));
                [(q[0] - mid[0]) as f32, (q[1] - mid[1]) as f32, q[2] as f32, q[3] as f32, q[4] as f32, q[5] as f32]
            }).collect()).collect(),
        }).collect();
        let puts = v["puts"].as_object().into_iter().flatten().map(|(k, l)| {
            let l: Vec<&Value> = l.as_array().into_iter().flatten().collect();
            (k.clone(), l.chunks_exact(9).map(|r| {
                let f = |k: usize| num(r[k]) as f32;
                Put { x: (num(r[0]) - mid[0]) as f32, z: (num(r[1]) - mid[1]) as f32, spin: f(2), scale: f(3), lean: f(4), way: f(5), sink: f(6), follow: f(7), y: r[8].as_f64().map(|y| y as f32) }
            }).collect())
        }).collect();
        Ok(Spec { world: args::s(v, "world", "").into(), at, origin: mid.map(|x| x as f32), step: args::pos(v, "step", 1.0)?, n, sea: v["sea"].as_f64().map(|x| x as f32), mat: args::s(v, "mat", "").into(), texture: args::u(v, "texture", 1024), empty, h, c, ways, puts })
    }

    pub fn wide(&self) -> f32 {
        self.step * self.n as f32
    }

    pub fn low(&self, parts: usize) -> Vec<f32> {
        let (n, row) = (self.n / parts, self.n + 3);
        (0..parts * parts).map(|k| {
            let (i, j) = (k % parts * n, k / parts * n);
            (j..=j + n).flat_map(|b| (i..=i + n).map(move |a| (a, b))).map(|(a, b)| self.h[(b + 1) * row + a + 1]).fold(f32::MAX, f32::min)
        }).collect()
    }

    pub fn fine(&self) -> f32 {
        self.wide() / FINE
    }

    pub fn mark(&self, h: &mut Hash) {
        self.at.iter().for_each(|x| h.word(*x));
        h.text(&format!("{} {} {:?} {:?} {}", self.step, self.n, self.sea, self.origin, self.texture));
        self.h.iter().for_each(|x| h.word(x.to_bits()));
        self.c.iter().for_each(|x| h.word(*x));
        for w in &self.ways {
            h.text(&format!("{} {}", w.water, w.half));
            w.list.iter().for_each(|l| { h.word(l.len() as u32); l.iter().flatten().for_each(|x| h.word(x.to_bits())); });
        }
        for l in self.puts.values() {
            h.word(l.len() as u32);
            for p in l {
                [p.x, p.z, p.spin, p.scale, p.lean, p.way, p.sink, p.follow, p.y.unwrap_or(f32::MIN)].iter().for_each(|x| h.word(x.to_bits()));
            }
        }
    }
}
