use engine_core_mesh::v::*;

pub struct Field {
    axes: [V3; 3],
    lo: V2,
    hi: V2,
    n: [usize; 2],
    cells: Vec<Vec<u32>>,
    tris: Vec<([V3; 3], V3)>,
    pub area: f64,
    flat: f64,
    steep: f32,
}

impl Field {
    pub fn new(tris: Vec<([V3; 3], V3)>, face: Option<V3>) -> Option<Field> {
        let up = face.unwrap_or(Y);
        let side = if face.is_some() { norm_or(cross(Y, up), X) } else { X };
        let axes = [side, if face.is_some() { cross(up, side) } else { Z }, up];
        let flat = |p: V3| [dot(p, axes[0]), dot(p, axes[1])];
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        let (mut area, mut seen, mut steep) = (0f64, 0f64, 1f32);
        for (t, n) in &tris {
            let own = len(cross(sub(t[1], t[0]), sub(t[2], t[0]))) as f64 * 0.5;
            area += own;
            seen += own * dot(*n, up).max(0.0) as f64;
            steep = steep.min(dot(*n, up));
            t.iter().map(|p| flat(*p)).for_each(|p| (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
        }
        if area <= 0.0 || seen <= 0.0 {
            return None;
        }
        let side = (tris.len() as f32).sqrt().clamp(1.0, 512.0);
        let n = [0, 1].map(|k| ((hi[k] - lo[k]) / (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-6) * side).ceil().max(1.0) as usize);
        let mut f = Field { axes, lo, hi, n, cells: vec![Vec::new(); n[0] * n[1]], tris: Vec::new(), area, flat: seen, steep: steep.max(0.15) };
        for (i, (t, _)) in tris.iter().enumerate() {
            let q = t.map(flat);
            let [a, b] = [0, 1].map(|k| [f.cell(q[0][k].min(q[1][k]).min(q[2][k]), k), f.cell(q[0][k].max(q[1][k]).max(q[2][k]), k)]);
            (b[0]..=b[1]).for_each(|y| (a[0]..=a[1]).for_each(|x| f.cells[y * f.n[0] + x].push(i as u32)));
        }
        f.tris = tris;
        Some(f)
    }

    fn cell(&self, x: f32, k: usize) -> usize {
        (((x - self.lo[k]) / (self.hi[k] - self.lo[k]).max(1e-6) * self.n[k] as f32) as usize).min(self.n[k] - 1)
    }

    pub fn waste(&self) -> f64 {
        ((self.hi[0] - self.lo[0]) as f64 * (self.hi[1] - self.lo[1]) as f64 / self.flat / self.steep as f64).clamp(1.0, 40.0)
    }

    pub fn pick(&self, r: [f32; 4]) -> Option<(V3, V3)> {
        let q = [0, 1].map(|k| self.lo[k] + (self.hi[k] - self.lo[k]) * r[k]);
        let mut hits: Vec<(f32, V3)> = Vec::new();
        for i in &self.cells[self.cell(q[1], 1) * self.n[0] + self.cell(q[0], 0)] {
            let (t, n) = &self.tris[*i as usize];
            let p = t.map(|p| [dot(p, self.axes[0]), dot(p, self.axes[1]), dot(p, self.axes[2])]);
            let (a, b, c) = ([p[1][0] - p[0][0], p[1][1] - p[0][1]], [p[2][0] - p[0][0], p[2][1] - p[0][1]], [q[0] - p[0][0], q[1] - p[0][1]]);
            let d = a[0] * b[1] - a[1] * b[0];
            if d.abs() < 1e-12 {
                continue;
            }
            let (u, v) = ((c[0] * b[1] - c[1] * b[0]) / d, (a[0] * c[1] - a[1] * c[0]) / d);
            if u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 {
                let h = p[0][2] + (p[1][2] - p[0][2]) * u + (p[2][2] - p[0][2]) * v;
                if !hits.iter().any(|x| (x.0 - h).abs() < 1e-3) {
                    hits.push((h, *n));
                }
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (h, n) = *hits.get((r[2] * hits.len() as f32) as usize)?;
        (r[3] * dot(n, self.axes[2]).max(self.steep) <= self.steep).then(|| (add(add(mul(self.axes[0], q[0]), mul(self.axes[1], q[1])), mul(self.axes[2], h)), n))
    }
}
