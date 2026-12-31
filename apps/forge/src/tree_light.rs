use crate::tree::{Node, P, add, dot, len, sub, unit};

pub struct Light {
    pub cell: f64,
    pub need: f64,
    pub turn: f64,
}

pub struct Shade {
    cell: f64,
    low: P,
    size: [usize; 3],
    leaf: f64,
    dark: Vec<f32>,
}

const DEEP: i64 = 10;

impl Shade {
    pub fn new(cell: f64, step: f64, lo: P, hi: P) -> Shade {
        let low = add(lo, [cell; 3], -3.0);
        let size = [0, 1, 2].map(|k| (((hi[k] - low[k]) / cell).ceil() as usize + 4).clamp(1, 256));
        Shade { cell, low, size, leaf: 0.7 * (step / cell).powi(2), dark: vec![0.0; size[0] * size[1] * size[2]] }
    }

    fn at(&self, p: P) -> [i64; 3] {
        [0, 1, 2].map(|k| ((p[k] - self.low[k]) / self.cell).floor() as i64)
    }

    fn spot(&self, c: [i64; 3]) -> Option<usize> {
        (0..3).all(|k| c[k] >= 0 && (c[k] as usize) < self.size[k]).then(|| (c[0] as usize) + self.size[0] * (c[1] as usize + self.size[1] * c[2] as usize))
    }

    pub fn cast(&mut self, p: P) {
        let c = self.at(p);
        for d in 0..=DEEP {
            let wide = (d + 1) / 2;
            let dim = self.leaf * 0.9f64.powi(d as i32) / ((2 * wide + 1) as f64).powi(2);
            for z in -wide..=wide {
                for x in -wide..=wide {
                    if let Some(i) = self.spot([c[0] + x, c[1] - d, c[2] + z]) {
                        self.dark[i] += dim as f32;
                    }
                }
            }
        }
    }

    pub fn light(&self, p: P) -> f64 {
        self.spot(self.at(p)).map_or(1.0, |i| (-self.dark[i] as f64).exp())
    }

    pub fn toward(&self, p: P) -> P {
        let c = self.at(p);
        let here = self.light(p);
        let mut out = [0.0; 3];
        for n in 0..27i64 {
            let d = [n / 9 - 1, n / 3 % 3 - 1, n % 3 - 1];
            let Some(i) = self.spot([c[0] + d[0], c[1] + d[1], c[2] + d[2]]) else { continue };
            let more = (-self.dark[i] as f64).exp() - here;
            let way = d.map(|x| x as f64);
            out = add(out, way, more / len(way).max(1.0));
        }
        if dot(out, out) < 1e-9 { [0.0; 3] } else { unit(out) }
    }
}

pub fn thin(nodes: &mut [Node], shade: &Shade, need: f64, under: f64, keep: &mut dyn FnMut() -> f64) -> usize {
    let n = nodes.len();
    let (mut sum, mut size, mut lost) = (vec![0f64; n], vec![0f64; n], 0);
    for i in (1..n).rev() {
        if nodes[i].kids.is_empty() {
            (sum[i], size[i]) = (shade.light(nodes[i].p), 1.0);
        }
        if let Some(u) = nodes[i].up {
            let (s, l) = (sum[i], size[i]);
            sum[u] += s;
            size[u] += l;
        }
    }
    for i in 1..n {
        let Some(u) = nodes[i].up else { continue };
        if nodes[u].off {
            nodes[i].off = true;
        } else if nodes[i].r < under && sum[i] / size[i].max(1e-6) < need * (0.7 + 0.6 * keep()) {
            nodes[i].off = true;
        }
        lost += nodes[i].off as usize;
    }
    for i in 0..n {
        let live: Vec<usize> = nodes[i].kids.iter().copied().filter(|k| !nodes[*k].off).collect();
        nodes[i].kids = live;
    }
    lost
}
