use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Panel {
    pub name: String,
    pub corners: [V2; 4],
    pub outline: Vec<V2>,
    pub cuts: Vec<usize>,
    pub at: V3,
    pub rot: V3,
    pub wrap: f32,
    pub grade: V2,
}

pub struct Opts {
    pub edge: f32,
    pub sew_steps: u32,
    pub drape_steps: u32,
    pub dt: f32,
    pub iters: u32,
    pub gravity: f32,
    pub thickness: f32,
    pub friction: f32,
    pub damping: f32,
    pub bend: f32,
    pub passes: u32,
}

pub struct Out {
    pub pos: Vec<V3>,
    pub uv: Vec<V2>,
    pub tris: Vec<[u32; 3]>,
    pub grid: Vec<(usize, usize)>,
    pub seam_gap: f32,
    pub stretch: f32,
    pub squash: f32,
    pub inside: usize,
    pub speed: f32,
    pub stretch_p99: f32,
    pub stretch_y: f32,
    pub sewn: usize,
}

impl Panel {
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let pts: &[V2] = if self.outline.is_empty() { &self.corners } else { &self.outline };
        pts.iter().fold((f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY), |b, q| (b.0.min(q[0]), b.1.max(q[0]), b.2.min(q[1]), b.3.max(q[1])))
    }
    pub fn sides(&self) -> usize {
        if self.outline.is_empty() { 4 } else { self.cuts.len() }
    }
    fn class(&self, s: usize) -> usize {
        if self.outline.is_empty() { s % 2 } else { s }
    }
}

fn vid(base: &[usize], grid: &[(usize, usize)], p: usize, i: usize, j: usize) -> usize {
    base[p] + j * grid[p].0 + i
}

fn side(base: &[usize], grid: &[(usize, usize)], p: usize, s: usize) -> Vec<usize> {
    let (nu, nv) = grid[p];
    match s {
        0 => (0..nu).map(|i| vid(base, grid, p, i, 0)).collect(),
        1 => (0..nv).map(|j| vid(base, grid, p, nu - 1, j)).collect(),
        2 => (0..nu).rev().map(|i| vid(base, grid, p, i, nv - 1)).collect(),
        _ => (0..nv).rev().map(|j| vid(base, grid, p, 0, j)).collect(),
    }
}

pub fn counts(panels: &[Panel], seams: &[(usize, usize, usize, usize)], edge: f32) -> Vec<Vec<usize>> {
    let n = |a: V2, b: V2| ((len(sub([a[0], a[1], 0.0], [b[0], b[1], 0.0])) / edge).ceil() as usize + 1).max(2);
    let mut cnt: Vec<Vec<usize>> = panels.iter().map(|p| {
        if p.outline.is_empty() {
            let c = p.corners;
            vec![n(c[0], c[1]).max(n(c[3], c[2])), n(c[1], c[2]).max(n(c[0], c[3]))]
        } else {
            (0..p.cuts.len()).map(|k| ((crate::sew_panel::poly_len(&crate::sew_panel::edge_poly(&p.outline, &p.cuts, k)) / edge).ceil() as usize + 1).max(2)).collect()
        }
    }).collect();
    for _ in 0..panels.len() * 2 + 2 {
        for &(a, sa, b, sb) in seams {
            let (ka, kb) = (panels[a].class(sa), panels[b].class(sb));
            let m = cnt[a][ka].max(cnt[b][kb]);
            cnt[a][ka] = m;
            cnt[b][kb] = m;
        }
    }
    cnt
}


fn place(p: &Panel, q: V2) -> V3 {
    let local = if p.wrap > 1e-6 {
        let a = q[0] / p.wrap;
        [p.wrap * fm::sinf(a), q[1], p.wrap * fm::cosf(a) - p.wrap]
    } else {
        [q[0], q[1], 0.0]
    };
    add(p.at, engine_core_mesh::Xf::trs([0.0; 3], p.rot, [1.0; 3]).dir(local))
}

pub fn sew(panels: &[Panel], seams: &[(usize, usize, usize, usize)], body: &[[V3; 3]], o: &Opts, uv_scale: f32) -> Result<Out, String> {
    let cnt = counts(panels, seams, o.edge);
    let mut grid: Vec<(usize, usize)> = cnt.iter().map(|c| (c[0], *c.get(1).unwrap_or(&0))).collect();
    let mut base = Vec::new();
    let (mut flat, mut pos, mut uv) = (Vec::new(), Vec::new(), Vec::new());
    let mut free: Vec<Option<crate::sew_panel::Meshed>> = Vec::new();
    let mut u0 = 0f32;
    for (pi, p) in panels.iter().enumerate() {
        base.push(flat.len());
        let (xmin, xmax, _, ymax) = p.bounds();
        if !p.outline.is_empty() {
            let m = crate::sew_panel::mesh(&p.outline, &p.cuts, &cnt[pi], o.edge).map_err(|e| format!("Panel {}: {e}", p.name))?;
            for q in &m.flat {
                let g = [q[0] * p.grade[0], q[1] * p.grade[1]];
                flat.push(g);
                pos.push(place(p, g));
                uv.push([(u0 + q[0] - xmin) * uv_scale, (ymax - q[1]) * uv_scale]);
            }
            grid[pi] = (m.flat.len(), m.tris.len());
            free.push(Some(m));
            u0 += (xmax - xmin) + 0.05;
            continue;
        }
        free.push(None);
        let (nu, nv) = grid[pi];
        let c = p.corners;
        for j in 0..nv {
            for i in 0..nu {
                let (s, t) = (i as f32 / (nu - 1) as f32, j as f32 / (nv - 1) as f32);
                let top = [c[0][0] + (c[1][0] - c[0][0]) * s, c[0][1] + (c[1][1] - c[0][1]) * s];
                let bot = [c[3][0] + (c[2][0] - c[3][0]) * s, c[3][1] + (c[2][1] - c[3][1]) * s];
                let q = [top[0] + (bot[0] - top[0]) * t, top[1] + (bot[1] - top[1]) * t];
                let g = [q[0] * p.grade[0], q[1] * p.grade[1]];
                flat.push(g);
                pos.push(place(p, g));
                uv.push([(u0 + q[0] - xmin) * uv_scale, (ymax - q[1]) * uv_scale]);
            }
        }
        u0 += (xmax - xmin) + 0.05;
    }
    let mut tris = Vec::new();
    for (pi, &(nu, nv)) in grid.iter().enumerate() {
        if let Some(m) = &free[pi] {
            tris.extend(m.tris.iter().map(|t| t.map(|v| v + base[pi] as u32)));
            continue;
        }
        for j in 0..nv - 1 {
            for i in 0..nu - 1 {
                let (a, b, c, d) = (vid(&base, &grid, pi, i, j), vid(&base, &grid, pi, i + 1, j), vid(&base, &grid, pi, i + 1, j + 1), vid(&base, &grid, pi, i, j + 1));
                let t = if (i + j) % 2 == 0 { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
                tris.extend(t.iter().map(|x| x.map(|v| v as u32)));
            }
        }
    }
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let edge_of = |p: usize, s: usize| -> Vec<usize> {
        match &free[p] {
            Some(m) => m.sides[s].iter().map(|v| v + base[p]).collect(),
            None => side(&base, &grid, p, s),
        }
    };
    for &(a, sa, b, sb) in seams {
        let (ea, eb) = (edge_of(a, sa), edge_of(b, sb));
        if ea.len() != eb.len() {
            return Err(format!("The two sides of the seam have {} and {} points", ea.len(), eb.len()));
        }
        pairs.extend(ea.iter().zip(eb.iter().rev()).map(|(x, y)| (*x, *y)));
    }
    let sim = crate::sew_sim::Sim::new(&flat, &tris, body, o);
    let (pos, seam_gap) = sim.sew(pos, &pairs, o);
    let mut root: Vec<usize> = (0..flat.len()).collect();
    fn find(r: &mut [usize], x: usize) -> usize {
        let mut x = x;
        while r[x] != x {
            r[x] = r[r[x]];
            x = r[x];
        }
        x
    }
    for &(a, b) in &pairs {
        let (ra, rb) = (find(&mut root, a), find(&mut root, b));
        if ra != rb {
            root[ra.max(rb)] = ra.min(rb);
        }
    }
    let class: Vec<usize> = (0..flat.len()).map(|v| find(&mut root, v)).collect();
    let (pos, st) = sim.drape(pos, &class, o);
    Ok(Out { pos, uv, tris, grid, seam_gap, stretch: st.0, squash: st.1, inside: st.2, speed: st.3, stretch_p99: st.4, stretch_y: st.5, sewn: pairs.len() })
}
