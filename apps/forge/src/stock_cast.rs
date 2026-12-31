use crate::args;
use crate::stage::{Stage, Tex};
use crate::stock_cut::{Dot3, below};
use crate::tnoise::sm;
use engine_api::{ApiError, Value, json};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::noise::{hash3, perlin};
use engine_core_mesh::v::*;
use std::collections::HashMap;
use std::sync::Arc;

struct Cast {
    seed: u32,
    color: V3,
    cloud: f32,
    pit: f32,
    pits: f32,
    grit: f32,
    pock: f32,
    leak: f32,
    cone: f32,
    tile: V2,
    tie: V2,
}

fn roll(i: [i32; 2], k: u32, seed: u32) -> f32 {
    (hash3(i[0], i[1], k as i32, seed) >> 8) as f32 / 16_777_216.0
}

impl Cast {
    fn holes(&self, i: [i32; 2], m: V2, px: f32) -> (f32, f32) {
        let (mut most, mut deep) = (0f32, 0f32);
        for (k, share) in [(1.0f32, 0.16f32), (0.5, 0.34), (0.24, 0.5)].into_iter().enumerate().map(|(n, x)| ((n as u32, x.0), x.1)) {
            let (n, size) = k;
            let a = self.pit * 0.001 * size;
            let cell = a * 2.2;
            let g = m.map(|x| (x / cell).floor() as i32);
            for q in 0..9 {
                let c = [g[0] + q % 3 - 1, g[1] + q / 3 - 1];
                let r = |j: u32| roll(c, j, self.seed ^ (hash3(i[0], i[1], n as i32, 91) >> 3));
                let at = [0, 1].map(|j| (c[j] as f32 + 0.2 + 0.6 * r(j as u32)) * cell);
                let p = [at[0] + i[0] as f32 * 7.7, at[1] + i[1] as f32 * 5.3, n as f32];
                let clump = sm(-0.02, 0.4, perlin(mul(p, 2.6), self.seed + 11) + 0.5 * perlin(mul(p, 9.0), self.seed + 12));
                if r(3) > self.pits * share * (0.1 + 2.3 * clump) * (0.6 + 0.7 * at[1] / self.tile[1]) {
                    continue;
                }
                let rad = a * 0.5 * (0.3 + 0.7 * r(4) * r(4) + 0.2 * r(5));
                let d = [m[0] - at[0], (m[1] - at[1]) * (0.8 + 0.5 * r(6))];
                let far = fm::sqrtf(d[0] * d[0] + d[1] * d[1]) * (1.0 + 0.55 * perlin([m[0] / rad, m[1] / rad, 3.0], self.seed + 13) + 0.3 * perlin([m[0] * 2.6 / rad, m[1] * 2.6 / rad, 5.0], self.seed + 19));
                let k = (0.5 - (far - rad) / px.max(rad * 0.3)).clamp(0.0, 1.0) * (rad * 2.0 / px).min(1.0);
                if k > most {
                    (most, deep) = (k, rad * 0.8 * (1.0 - (far / rad).min(1.0).powi(2)).max(0.15));
                }
            }
        }
        (most, deep)
    }

    fn specks(&self, q: V2, worn: f32, px: f32) -> f32 {
        let mut most = 0f32;
        for (n, cell, share, thick, wild) in [(0u32, 0.0052f32, 0.3 + 0.75 * worn, 0.40f32, 0.55f32), (1, 0.013, 0.02 + 0.8 * worn * worn, 0.3, 1.3)] {
            let g = q.map(|x| (x / cell).floor() as i32);
            for k in 0..9 {
                let c = [g[0] + k % 3 - 1, g[1] + k / 3 - 1];
                let r = |j: u32| roll(c, j, self.seed + 300 + n);
                if r(0) > self.pock * share {
                    continue;
                }
                let rad = cell * (0.1 + thick * r(1) * r(1));
                let d = [q[0] - (c[0] as f32 + 0.15 + 0.7 * r(2)) * cell, (q[1] - (c[1] as f32 + 0.15 + 0.7 * r(3)) * cell) * (0.55 + 0.6 * r(4))];
                let far = fm::sqrtf(d[0] * d[0] + d[1] * d[1]);
                if far > rad * 2.6 + px {
                    continue;
                }
                let far = far * (1.0 + wild * perlin([q[0] * 0.9 / rad, q[1] * 0.9 / rad, r(5) * 40.0], self.seed + 310));
                let k = (0.5 - (far - rad) / px.max(rad * 0.7)).clamp(0.0, 1.0) * (rad * 2.0 / px).min(1.0);
                most = most.max(k * (0.14 + 0.34 * r(6)));
            }
        }
        most
    }

    fn at(&self, p: V2, px: f32) -> (V3, f32, f32) {
        let i = [0, 1].map(|k| (p[k] / self.tile[k]).floor() as i32);
        let m = [0, 1].map(|k| p[k] - i[k] as f32 * self.tile[k]);
        let r = |k: u32| roll(i, k, self.seed);
        let q = [m[0] + i[0] as f32 * 7.7, m[1] + i[1] as f32 * 5.3, 0.0];
        let s = self.seed;
        let cloud = 0.6 * perlin(mul(q, 1.4), s) + 0.42 * perlin(mul(q, 4.1), s + 1) + 0.34 * perlin(mul(q, 12.0), s + 2) + 0.2 * perlin(mul(q, 34.0), s + 9);
        let run = perlin([q[0] * 9.0, q[1] * 0.9, 1.0], s + 3) + 0.5 * perlin([q[0] * 31.0, q[1] * 2.2, 1.0], s + 4);
        let blot = sm(0.05, 0.5, perlin(mul(q, 5.5), s + 14) + 0.6 * perlin(mul(q, 17.0), s + 15) + 0.35 * perlin(mul(q, 60.0), s + 16));
        let pale = sm(0.1, 0.55, perlin(mul(q, 3.1), s + 17) + 0.5 * perlin(mul(q, 21.0), s + 18));
        let mut tone = 1.0 + self.cloud * (0.46 * cloud + 0.2 * run - 0.2 * blot + 0.15 * pale) + (0.34 * self.cloud + 0.13) * (r(1) - 0.5);
        let (mut lift, mut rough) = (0.0002 * perlin(mul(q, 60.0), s + 5), 0.06 * cloud);
        if r(2) < 0.3 {
            let y = self.tile[1] * (0.25 + 0.6 * r(3)) + 0.02 * perlin([q[0] * 2.4, 5.0, r(4) * 9.0], s + 6) + 0.006 * perlin([q[0] * 15.0, 5.0, 1.0], s + 7);
            let d = m[1] - y;
            tone -= self.cloud * (0.1 * fm::expf(-(d / 0.006).powi(2)) + if d < 0.0 { 0.05 * fm::expf(d / 0.09) } else { 0.0 });
        }
        let edges = [(m[0], m[1], 0u32), (self.tile[0] - m[0], m[1], 1), (m[1], m[0], 2), (self.tile[1] - m[1], m[0], 3)];
        for (d, along, k) in edges {
            if d > 0.2 {
                continue;
            }
            let t = [along * 1.0, k as f32 * 3.1 + i[0] as f32 * 1.7, i[1] as f32 * 2.3];
            let n = |f: f32, j: u32| perlin([t[0] * f, t[1], t[2]], s + 20 + j);
            let half = 0.0013 + 0.0013 * (n(8.0, 0) + 0.4 * n(40.0, 1) + 0.3).max(0.0);
            let line = (0.5 - (d - half) / px.max(0.0004)).clamp(0.0, 1.0);
            let fin = sm(0.05, 0.4, n(3.0, 2) + 0.3 * n(26.0, 3)) * (1.0 - ((d - half - 0.0018) / 0.0018).abs()).max(0.0);
            let leak = self.leak * sm(-0.05, 0.5, n(2.2, 4) + 0.35 * n(12.0, 5)) * fm::expf(-d / (0.01 + 0.036 * (0.5 + n(7.0, 6)).max(0.0)));
            let sand = perlin([q[0] * 330.0, q[1] * 330.0, 4.0], s + 30);
            tone *= (1.0 - 0.62 * line) * (1.0 - leak * (0.42 + 0.6 * sand.max(0.0))) * (1.0 + 0.05 * fm::expf(-d / 0.04) * (0.4 + n(5.0, 7)));
            lift += 0.0007 * fin - 0.0014 * line - 0.0007 * leak * (0.5 + sand) + (r(8 + k) - 0.5) * 0.0012 * fm::expf(-d / 0.004);
            rough += 0.2 * leak;
        }
        if self.tie[0] > 0.0 && self.tie[1] > 0.0 {
            let c = [0, 1].map(|k| ((m[k] / self.tie[k]).floor() + 0.5) * self.tie[k]);
            let j = [(c[0] / self.tie[0]) as i32 + i[0] * 31, (c[1] / self.tie[1]) as i32 + i[1] * 17];
            let own = |k: u32| roll(j, k, s + 60);
            let (dx, dy, big) = (m[0] - c[0] - 0.004 * (own(0) - 0.5), m[1] - c[1] - 0.004 * (own(1) - 0.5), self.cone * 0.001);
            let far = fm::sqrtf(dx * dx + dy * dy) + 0.0005 * perlin([m[0] * 160.0, m[1] * 160.0, own(2) * 9.0], s + 61);
            let inside = (0.5 - (far - big) / px.max(0.0008)).clamp(0.0, 1.0);
            if far < big * 3.0 {
                let ring = (1.0 - ((far - big * 0.86) / (big * 0.1).max(px * 0.8)).abs()).max(0.0);
                let shade = 1.02 - 0.66 * sm(-0.1, 0.95, dy / big);
                let plug = (0.72 + 0.3 * own(3)) * shade * (1.0 + 0.1 * perlin([m[0] * 90.0, m[1] * 90.0, 7.0], s + 62));
                tone = tone * (1.0 - inside) + plug * inside;
                tone *= (1.0 - 0.62 * ring * sm(-1.0, 0.4, dy / big)) * (1.0 - 0.14 * (1.0 - inside) * fm::expf(-(far - big).max(0.0) / 0.006));
                lift -= 0.005 * sm(big, big * 0.8, far) * (0.5 + 0.7 * own(4));
            }
            if dy < 0.0 && own(5) < 0.55 {
                let (long, wide) = (0.05 + 0.22 * own(6) * own(6), 0.0045 + 0.004 * own(7));
                let bend = dx - 0.004 * perlin([m[1] * 14.0, own(2) * 20.0, 2.0], s + 63);
                tone *= 1.0 - 0.2 * (1.0 - inside) * fm::expf(-(bend / wide).powi(2)) * sm(-long, 0.0, dy);
            }
        }
        let (hole, deep) = self.holes(i, m, px);
        tone *= 1.0 - (0.28 + 0.46 * sm(0.0012, 0.005, deep)) * hole;
        let tall = [q[0], q[1] * 0.45, 2.0];
        let worn = sm(-0.25, 0.6, 0.4 * perlin(mul(tall, 3.4), s + 50) + 0.55 * perlin(mul(tall, 13.0), s + 51) + 0.6 * perlin(mul(tall, 42.0), s + 52));
        let pock = self.specks([q[0], q[1]], worn, px);
        tone *= 1.0 - pock;
        lift -= 0.0024 * pock;
        let drag = perlin([q[0] * 150.0, q[1] * 3.4, 8.0], s + 56) + 0.6 * perlin([q[0] * 420.0, q[1] * 7.0, 8.0], s + 57);
        tone *= 1.0 + 0.05 * self.cloud * drag + 0.13 * self.cloud * sm(0.62, 0.95, drag);
        lift -= hole * deep.min(0.003);
        tone *= 1.0 + self.grit * (1.3 * perlin(mul(q, 420.0), s + 40) * (0.0024 / px.max(0.0024)) + 0.8 * perlin(mul(q, 130.0), s + 41));
        let warm = 0.022 * (r(12) - 0.5) + 0.02 * perlin(mul(q, 0.9), s + 42) + 0.05 * perlin(mul(tall, 24.0), s + 43) + 0.03 * perlin(mul(tall, 70.0), s + 44);
        ([1.0 + warm, 1.0, 1.0 - 1.4 * warm].iter().zip(self.color).map(|(k, c)| (k * c * tone).clamp(0.0, 1.0)).collect::<Vec<_>>().try_into().unwrap_or(self.color), lift, rough + 0.12 * hole)
    }
}

pub fn sheet(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let c = args::color(a, "color", [0.4, 0.39, 0.37, 1.0])?;
    let two = |k: &str, d: V2| { let v = args::floats(a, k); [0, 1].map(|i| v.get(i).copied().unwrap_or(d[i])) };
    let (tile, tie, many) = (two("tile", [1.8, 0.9]), two("tie", [0.6, 0.45]), two("many", [4.0, 8.0]));
    let cast = Cast { seed: args::u(a, "seed", 1), color: [c[0], c[1], c[2]], cloud: args::f(a, "cloud", 0.5), pit: args::f(a, "pit", 8.0).max(0.5), pits: args::f(a, "pits", 0.4), grit: args::f(a, "grit", 0.06), pock: args::f(a, "pock", 0.5), leak: args::f(a, "leak", 0.5), cone: args::f(a, "cone", 14.0), tile, tie };
    let wide = args::u(a, "size", 4096).clamp(256, 8192);
    let px = tile[0] * many[0] / wide as f32;
    let high = ((tile[1] * many[1] / px) as u32).next_multiple_of(4 * (wide / 256).next_power_of_two().max(1));
    let py = tile[1] * many[1] / high as f32;
    let smooth = args::f(a, "rough", 0.6);
    let rows = crate::par::rows(high, &|y| (0..wide).map(|x| cast.at([(x as f32 + 0.5) * px, (y as f32 + 0.5) * py], px)).collect::<Vec<_>>());
    let mut out = [Tex::new(wide, high, true), Tex::new(wide, high, false), Tex::new(wide / 2, high / 2, false)];
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let get = |x: i64, y: i64| rows[y.rem_euclid(high as i64) as usize][x.rem_euclid(wide as i64) as usize].1;
    for y in 0..high {
        for x in 0..wide {
            let c = rows[y as usize][x as usize].0;
            let (i, j) = (x as i64, y as i64);
            let e = norm([(-(get(i + 1, j) - get(i - 1, j)) / (2.0 * px)).clamp(-1.6, 1.6), ((get(i, j + 1) - get(i, j - 1)) / (2.0 * py)).clamp(-1.6, 1.6), 1.0]);
            out[0].put(x, y, [crate::color::to_byte(c[0]), crate::color::to_byte(c[1]), crate::color::to_byte(c[2]), 255]);
            out[1].put(x, y, [b(e[0] * 0.5 + 0.5), b(e[1] * 0.5 + 0.5), b(e[2] * 0.5 + 0.5), 255]);
        }
    }
    for y in 0..high / 2 {
        for x in 0..wide / 2 {
            let four = |k: fn(&(V3, f32, f32)) -> f32| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|d| k(&rows[(y * 2 + d.1) as usize][(x * 2 + d.0) as usize])).sum::<f32>() * 0.25;
            out[2].put(x, y, [b(smooth + four(|t| t.2)), 128, b(1.0 + four(|t| (t.1 / 0.006).clamp(-0.6, 0.0))), 0]);
        }
    }
    let mut m = st.mat(&id);
    (m.base, m.base_tex, m.normal_tex, m.data_tex) = ([1.0; 4], Some(format!("{id}.base")), Some(format!("{id}.normal")), Some(format!("{id}.data")));
    for k in ["surf.rough_map", "surf.normal", "surf.cavity"] {
        m.put(k, 1.0);
    }
    for (t, k) in out.into_iter().zip(["base", "normal", "data"]) {
        st.texs.insert(format!("{id}.{k}"), Arc::new(t));
    }
    st.mats.insert(id.clone(), m);
    st.tiles.insert(id.clone(), [1.0; 2]);
    Ok(json!({"id": id, "size": [wide, high], "mm": px * 1000.0}))
}

struct Face {
    n: V3,
    u: V3,
    v: V3,
    off: f32,
    tris: Vec<[Dot3; 3]>,
    from: f32,
}

fn origin(f: &Face, wide: f32, tie: f32, cone: f32) -> f32 {
    let mut ends: HashMap<[i64; 4], (i32, [f32; 4])> = HashMap::new();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for t in &f.tris {
        let q = t.map(|d| [dot(d.p, f.u), dot(d.p, f.v)]);
        for k in 0..3 {
            let (a, b) = (q[k], q[(k + 1) % 3]);
            (lo, hi) = (lo.min(a[0]), hi.max(a[0]));
            let g = |x: f32| (x * 2000.0).round() as i64;
            let (a, b) = if (g(a[0]), g(a[1])) > (g(b[0]), g(b[1])) { (b, a) } else { (a, b) };
            ends.entry([g(a[0]), g(a[1]), g(b[0]), g(b[1])]).or_insert((0, [a[0], a[1], b[0], b[1]])).0 += 1;
        }
    }
    let mut edges: Vec<(f32, f32)> = ends.into_values().filter(|(n, e)| *n == 1 && (e[0] - e[2]).abs() < 2e-3 && (e[1] - e[3]).abs() > 0.05).map(|(_, e)| (e[0], (e[1] - e[3]).abs())).collect();
    edges.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let small = hi - lo < wide * 0.6;
    let cost = |o: f32| {
        let own: f32 = edges.iter().map(|(h, w)| {
            let r = (h - o).rem_euclid(wide);
            let d = r.min(wide - r);
            let t = if tie > 0.0 { let q = r.rem_euclid(tie) - tie * 0.5; if q.abs() < cone { 0.8 } else { 0.0 } } else { 0.0 };
            w * (t + if d < 4e-3 { 0.0 } else if d < 0.35 { 1.35 - d } else { 0.15 })
        }).sum();
        own + if small && tie > 0.0 { 40.0 * (((lo + hi) * 0.5 - o).rem_euclid(tie) - tie * 0.5).abs() } else { 0.0 }
    };
    let many = (wide / 0.005) as usize;
    (0..many).map(|k| lo + k as f32 * wide / many as f32).chain(edges.iter().map(|e| e.0)).map(|o| (cost(o), o)).fold((f32::MAX, lo), |a, b| if b.0 < a.0 - 1e-5 { b } else { a }).1
}

pub fn form(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let two = |k: &str, d: V2| { let v = args::floats(a, k); [0, 1].map(|i| v.get(i).copied().unwrap_or(d[i])) };
    let (id, mat, only) = (args::s(a, "id", ""), args::s(a, "mat", ""), args::strs(a, "only"));
    let (tile, tie, many, seed, base) = (two("tile", [1.8, 0.9]), two("tie", [0.6, 0.45]), two("many", [4.0, 8.0]).map(|x| x as u32), args::u(a, "seed", 1), args::f(a, "base", 0.0));
    let ob = st.obj_mut(id)?;
    let (m, xf) = (&ob.mesh, ob.xf);
    let (mut out, mut faces) = (Mesh::new(), Vec::<Face>::new());
    let mut seen: HashMap<[u32; 8], u32> = HashMap::new();
    let mut add_poly = |out: &mut Mesh, poly: &[Dot3], uv: &dyn Fn(V3) -> V2, slot: u16| {
        let ids: Vec<u32> = poly.iter().map(|d| {
            let t = uv(d.p);
            *seen.entry([d.p[0], d.p[1], d.p[2], d.n[0], d.n[1], d.n[2], t[0], t[1]].map(|x| (x + 0.0).to_bits())).or_insert_with(|| out.push(d.p, d.n, t, d.c))
        }).collect();
        for k in 1..ids.len().saturating_sub(1) {
            let t = [ids[0], ids[k], ids[k + 1]];
            if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                out.push_tri(t[0], t[1], t[2], slot);
            }
        }
    };
    for t in 0..m.nt() {
        let name = m.mats.get(m.tri_mat[t] as usize).cloned().unwrap_or_default();
        let tri = m.tri(t).map(|i| Dot3 { p: xf.point(m.pos[i]), q: xf.point(m.pos[i]), n: xf.normal(m.nrm[i]), c: m.col[i] });
        if !only.is_empty() && !only.contains(&name) {
            let slot = out.mat(&name);
            let uv = m.tri(t).map(|i| m.uv[i]);
            add_poly(&mut out, &tri, &|p| (0..3).find(|k| tri[*k].p == p).map_or(uv[0], |k| uv[k]), slot);
            continue;
        }
        let n = norm_or(cross(sub(tri[1].p, tri[0].p), sub(tri[2].p, tri[0].p)), Y);
        let k = (0..3).max_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs())).unwrap_or(0);
        let axis = [X, Y, Z][k];
        let n = mul(axis, n[k].signum());
        let (u, v) = if k == 1 { (X, mul(Z, -n[1])) } else { (cross(Y, n), Y) };
        let off = dot(tri[0].p, n);
        match faces.iter_mut().find(|f| dot(f.n, n) > 0.9 && (f.off - off).abs() < 0.006) {
            Some(f) => f.tris.push(tri),
            None => faces.push(Face { n, u, v, off, tris: vec![tri], from: 0.0 }),
        }
    }
    let slot = out.mat(mat);
    for (q, f) in faces.iter_mut().enumerate() {
        f.from = origin(f, tile[0], tie[0], args::f(a, "cone", 14.0) * 0.001 + 0.008);
        let up = if f.n[1].abs() > 0.9 { 0.0 } else { base };
        for t in &f.tris {
            let g = t.map(|d| [(dot(d.p, f.u) - f.from) / tile[0], (dot(d.p, f.v) - up) / tile[1]]);
            let span = |k: usize| { let l = g.map(|x| x[k]); ((l[0].min(l[1]).min(l[2]) + 1e-4).floor() as i32, (l[0].max(l[1]).max(l[2]) - 1e-4).ceil() as i32) };
            let ((x0, x1), (y0, y1)) = (span(0), span(1));
            let (su, sv) = (|p: V3| (dot(p, f.u) - f.from) / tile[0], |p: V3| (dot(p, f.v) - up) / tile[1]);
            let mut rest = t.to_vec();
            for i in x0..x1.max(x0 + 1) {
                let mut col = if i + 1 < x1 { below(&rest, &su, (i + 1) as f32, true) } else { rest.clone() };
                rest = below(&rest, &su, (i + 1) as f32, false);
                for j in y0..y1.max(y0 + 1) {
                    let cell = if j + 1 < y1 { below(&col, &sv, (j + 1) as f32, true) } else { col.clone() };
                    col = below(&col, &sv, (j + 1) as f32, false);
                    if cell.len() < 3 {
                        continue;
                    }
                    let r = |k: u32| hash3(i, j, (q as i32) * 8 + k as i32, seed ^ crate::fnv(id.as_bytes()) as u32) >> 5;
                    let (cx, cy, turn) = ((r(0) % many[0]) as f32, (r(1) % many[1]) as f32, r(2) % 2 == 1);
                    add_poly(&mut out, &cell, &|p| {
                        let (x, y) = ((su(p) - i as f32).clamp(0.0, 1.0), (sv(p) - j as f32).clamp(0.0, 1.0));
                        [(cx + if turn { 1.0 - x } else { x }) / many[0] as f32, (cy + y) / many[1] as f32]
                    }, slot);
                }
            }
        }
    }
    let tris = out.nt();
    (ob.mesh, ob.xf) = (out, Xf::ID);
    Ok(json!({"id": id, "tris": tris, "faces": faces.len()}))
}
