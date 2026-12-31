use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

mod atlas;
mod beat;
mod bundle;
mod cast;
mod eyes;
mod grid;
mod hull;
mod kinds;
mod lumps;
mod make;
mod melt;
mod pits;
mod place;
mod plain;
mod ring;
mod same;
mod seam;
mod sparse;
mod spin;
pub(crate) mod steps;
mod stick;
mod wedge;

pub use bundle::parted;
pub use make::register;

#[derive(Clone, Default)]
pub struct Low {
    pub mesh: Mesh,
    pub ray: Vec<V3>,
    pub flat: Vec<V2>,
    pub chart: Vec<u32>,
    pub tag: Vec<u32>,
    pub charts: u32,
    pub tags: u32,
    pub like: Vec<(u32, Xf)>,
}

impl Low {
    pub fn next_chart(&mut self) -> u32 {
        self.twin(self.charts, Xf::ID)
    }

    pub fn twin(&mut self, of: u32, by: Xf) -> u32 {
        self.like.push((of, by));
        self.charts += 1;
        self.charts - 1
    }

    pub fn sheets(&self) -> usize {
        self.like.iter().enumerate().filter(|(k, l)| l.0 == *k as u32).count()
    }

    pub fn next_tag(&mut self) -> u32 {
        self.tags += 1;
        self.tags - 1
    }

    pub fn push(&mut self, p: V3, n: V3, ray: V3, uv: V2) -> u32 {
        self.ray.push(ray);
        self.flat.push(uv);
        self.mesh.push(p, n, uv, [255; 4])
    }

    pub fn raw(&mut self, t: [u32; 3], chart: u32, tag: u32) {
        self.mesh.push_tri(t[0], t[1], t[2], 0);
        self.chart.push(chart);
        self.tag.push(tag);
    }

    pub fn face(&mut self, t: [u32; 3], chart: u32, tag: u32) {
        let p = t.map(|i| self.mesh.pos[i as usize]);
        let n = t.iter().fold([0.0; 3], |s, i| add(s, self.mesh.nrm[*i as usize]));
        let t = if dot(cross(sub(p[1], p[0]), sub(p[2], p[0])), n) < 0.0 { [t[0], t[2], t[1]] } else { t };
        self.raw(t, chart, tag);
    }

    pub fn keep(&mut self, on: &[bool]) {
        let mut at = vec![u32::MAX; self.mesh.nv()];
        let mut out = Low { charts: self.charts, tags: self.tags, like: self.like.clone(), ..Low::default() };
        out.mesh.mats = self.mesh.mats.clone();
        let two = !self.mesh.uv2.is_empty();
        for t in (0..self.mesh.nt()).filter(|t| on[*t]) {
            let q = self.mesh.tri(t).map(|v| {
                if at[v] == u32::MAX {
                    at[v] = out.push(self.mesh.pos[v], self.mesh.nrm[v], self.ray[v], self.flat[v]);
                    out.mesh.col[at[v] as usize] = self.mesh.col[v];
                    if two {
                        out.mesh.uv2.resize(at[v] as usize + 1, [0.0; 2]);
                        out.mesh.uv2[at[v] as usize] = self.mesh.uv2[v];
                    }
                }
                at[v]
            });
            out.raw(q, self.chart[t], self.tag[t]);
            if let Some(k) = out.mesh.tri_mat.last_mut() {
                *k = self.mesh.tri_mat[t];
            }
        }
        *self = out;
    }
}
