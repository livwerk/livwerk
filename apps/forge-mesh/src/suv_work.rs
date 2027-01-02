use crate::suv::{self, WQ};
use engine_core_mesh::collapse::{Cand, Cost, Net, Quad, d3, qadd};
use engine_core_mesh::v::*;

pub struct Chart {
    pub twed: Vec<[u32; 3]>,
    pub uvsign: Vec<i8>,
    pub uv: Vec<[f64; 2]>,
    pub col: Vec<[f32; 7]>,
    pub wq: Vec<WQ>,
    pub bq: Vec<Quad>,
}

pub fn uv_area(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

impl Chart {
    fn wedges(&self, net: &Net, v: u32) -> Vec<u32> {
        let mut out: Vec<u32> = net.live(v).map(|t| {
            let k = net.tris[t as usize].iter().position(|x| *x == v).unwrap_or(0);
            self.twed[t as usize][k]
        }).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

impl Cost for Chart {
    type Plan = Vec<(u32, u32, WQ)>;

    fn plan(&self, net: &Net, a: u32, b: u32) -> Option<(Quad, Self::Plan)> {
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        for t in net.live(a) {
            let tri = net.tris[t as usize];
            if let (Some(ka), Some(kb)) = (tri.iter().position(|x| *x == a), tri.iter().position(|x| *x == b)) {
                pairs.push((self.twed[t as usize][ka], self.twed[t as usize][kb]));
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        if pairs.len() == 2 && (pairs[0].0 == pairs[1].0 || pairs[0].1 == pairs[1].1) {
            return None;
        }
        let (mut groups, mut q) = (Vec::new(), qadd(&self.bq[a as usize], &self.bq[b as usize]));
        for w in self.wedges(net, a) {
            let partner = pairs.iter().find(|p| p.0 == w).map(|p| p.1);
            let x = partner.map_or(self.wq[w as usize], |p| suv::wadd(&self.wq[w as usize], &self.wq[p as usize]));
            q = qadd(&q, &suv::reduced(&x));
            groups.push((w, partner.unwrap_or(u32::MAX), x));
        }
        for w in self.wedges(net, b) {
            if !pairs.iter().any(|p| p.1 == w) {
                q = qadd(&q, &suv::reduced(&self.wq[w as usize]));
                groups.push((w, u32::MAX, self.wq[w as usize]));
            }
        }
        Some((q, groups))
    }

    fn fits(&self, net: &Net, c: &Cand, groups: &Self::Plan) -> bool {
        let p64 = d3(c.to);
        let new_uv: Vec<(u32, [f64; 2])> = groups.iter().flat_map(|g| {
            let s = suv::best_uv(&g.2, p64).unwrap_or(self.uv[g.0 as usize]);
            [(g.0, s), (g.1, s)]
        }).collect();
        let uv_of = |w: u32| new_uv.iter().find(|x| x.0 == w).map_or(self.uv[w as usize], |x| x.1);
        net.around(c.a, c.b).all(|(v, t)| {
            let (tri, wd, sg) = (net.tris[t as usize], self.twed[t as usize], self.uvsign[t as usize]);
            let s: [[f64; 2]; 3] = core::array::from_fn(|k| if tri[k] == v { uv_of(wd[k]) } else { self.uv[wd[k] as usize] });
            sg == 0 || uv_area(s[0], s[1], s[2]) * sg as f64 > 0.0
        })
    }

    fn join(&mut self, net: &Net, c: &Cand, groups: Self::Plan, keep: u32) {
        let near = [c.a, c.b].map(|v| dist(c.to, net.pos[v as usize]));
        for g in &groups {
            if g.1 != u32::MAX {
                let k = if near[0] + near[1] > 0.0 { near[0] / (near[0] + near[1]) } else { 0.5 };
                self.col[g.0 as usize] = [0, 1, 2, 3, 4, 5, 6].map(|i| self.col[g.0 as usize][i] * (1.0 - k) + self.col[g.1 as usize][i] * k);
            }
            self.wq[g.0 as usize] = g.2;
            if let Some(s) = suv::best_uv(&g.2, d3(c.to)) {
                self.uv[g.0 as usize] = s;
            }
        }
        for t in [c.a, c.b].into_iter().flat_map(|v| net.live(v)) {
            for x in &mut self.twed[t as usize] {
                if let Some(g) = groups.iter().find(|g| g.1 == *x) {
                    *x = g.0;
                }
            }
        }
        self.bq[keep as usize] = qadd(&self.bq[c.a as usize], &self.bq[c.b as usize]);
    }
}
