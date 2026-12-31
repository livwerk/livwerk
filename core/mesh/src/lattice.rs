use crate::mesh::Mesh;
use crate::normals;
use crate::v::*;

pub struct Lattice {
    pub res: [usize; 3],
    pub lo: V3,
    pub hi: V3,
    pub pts: Vec<V3>,
}

impl Lattice {
    pub fn new(res: [usize; 3], lo: V3, hi: V3) -> Lattice {
        let res = res.map(|r| r.clamp(2, 9));
        let (mut lo, mut hi) = (lo, hi);
        for k in 0..3 {
            if hi[k] - lo[k] < 1e-6 {
                lo[k] -= 1e-3;
                hi[k] += 1e-3;
            }
        }
        let mut pts = Vec::with_capacity(res[0] * res[1] * res[2]);
        for k in 0..res[2] {
            for j in 0..res[1] {
                for i in 0..res[0] {
                    let t = [i as f32 / (res[0] - 1) as f32, j as f32 / (res[1] - 1) as f32, k as f32 / (res[2] - 1) as f32];
                    pts.push([0, 1, 2].map(|a| lo[a] + (hi[a] - lo[a]) * t[a]));
                }
            }
        }
        Lattice { res, lo, hi, pts }
    }

    pub fn at(&self, i: usize, j: usize, k: usize) -> Option<usize> {
        (i < self.res[0] && j < self.res[1] && k < self.res[2]).then(|| i + self.res[0] * (j + self.res[1] * k))
    }

    pub fn eval(&self, p: V3) -> V3 {
        let s: [f32; 3] = [0, 1, 2].map(|a| ((p[a] - self.lo[a]) / (self.hi[a] - self.lo[a])).clamp(0.0, 1.0));
        let inside = [0, 1, 2].map(|a| self.lo[a] + (self.hi[a] - self.lo[a]) * s[a]);
        let mut b = [[0f32; 9]; 3];
        for a in 0..3 {
            bernstein(self.res[a] - 1, s[a], &mut b[a]);
        }
        let mut q = [0f32; 3];
        for k in 0..self.res[2] {
            for j in 0..self.res[1] {
                let wjk = b[1][j] * b[2][k];
                for i in 0..self.res[0] {
                    q = madd(q, self.pts[i + self.res[0] * (j + self.res[1] * k)], b[0][i] * wjk);
                }
            }
        }
        add(q, sub(p, inside))
    }
}

fn bernstein(d: usize, s: f32, out: &mut [f32; 9]) {
    *out = [0.0; 9];
    out[0] = 1.0;
    for n in 1..=d {
        for i in (0..=n).rev() {
            let left = if i > 0 { out[i - 1] } else { 0.0 };
            out[i] = (1.0 - s) * out[i] + s * left;
        }
    }
}

pub fn deform(m: &mut Mesh, lat: &Lattice, crease_deg: f32) {
    for p in &mut m.pos {
        *p = lat.eval(*p);
    }
    normals::auto(m, crease_deg);
}
