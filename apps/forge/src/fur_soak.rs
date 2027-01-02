use crate::fur::Fur;
use crate::stage::Stage;
use engine_core_mesh::topo;
use engine_core_mesh::v::*;

pub struct Soak {
    keys: Vec<Vec<u8>>,
}

const FPS: f32 = 16.0;
const SEEP: f32 = 0.055;

fn source(st: &Stage, f: &Fur, t: f32) -> Vec<f32> {
    f.on.iter().flat_map(|(id, n)| st.wets.get(id).map(|w| w.at(t)).filter(|l| l.len() == *n).unwrap_or_else(|| vec![0.0; *n])).collect()
}

impl Soak {
    pub fn run(st: &Stage, f: &Fur, secs: f32) -> Option<Soak> {
        let dry = f.on.iter().filter_map(|(id, _)| st.wets.get(id)).map(|w| if w.dry > 0.0 { w.dry } else { f32::INFINITY }).reduce(f32::min)?;
        let (m, weld) = (&f.rest, topo::weld(&f.rest.pos, 1e-6));
        let spot: Vec<usize> = weld.class.iter().map(|c| *c as usize).collect();
        let mut at = vec![[0f32; 3]; weld.n];
        spot.iter().zip(&m.pos).for_each(|(c, p)| at[*c] = *p);
        let h = 1.0 / FPS;
        let mut ways: Vec<(u32, u32, f32)> = (0..m.nt()).flat_map(|t| { let v = m.tri(t).map(|v| spot[v]); [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] }).filter(|(a, b)| a != b).map(|(a, b)| {
            let (a, b) = if at[a][1] >= at[b][1] { (a, b) } else { (b, a) };
            let d = sub(at[a], at[b]);
            let long = len(d).max(1e-6);
            (a as u32, b as u32, (h * (SEEP * d[1] / long + 0.006) / long).min(0.45))
        }).collect();
        ways.sort_unstable_by_key(|w| (w.0, w.1));
        ways.dedup_by_key(|w| (w.0, w.1));
        let fade = (-2.3 * h / dry).exp();
        let mut now = vec![0f32; weld.n];
        let keys = (0..=(secs * FPS).ceil() as usize).map(|k| {
            let was = now.clone();
            for (a, b, k) in &ways {
                let (a, b) = (*a as usize, *b as usize);
                now[b] = now[b].max(was[b] + (was[a] - was[b]).max(0.0) * k);
            }
            now.iter_mut().for_each(|x| *x *= fade);
            for (c, w) in spot.iter().zip(source(st, f, k as f32 * h)) {
                now[*c] = now[*c].max(w);
            }
            spot.iter().map(|c| (now[*c].clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect()
        }).collect();
        Some(Soak { keys })
    }

    pub fn at(&self, t: f32) -> Vec<f32> {
        let q = (t * FPS).clamp(0.0, (self.keys.len() - 1) as f32);
        let i = q as usize;
        let (a, b, k) = (&self.keys[i], &self.keys[(i + 1).min(self.keys.len() - 1)], q - i as f32);
        a.iter().zip(b).map(|(a, b)| (*a as f32 + (*b as f32 - *a as f32) * k) / 255.0).collect()
    }
}
