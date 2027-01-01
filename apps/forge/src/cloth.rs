use crate::cloth_line as line;
use crate::cloth_net::{Net, Run, Sheet, Tie};
use crate::cloth_patch::{Patch, Shape, slab};
use crate::cloth_shirr::Shirr;
use crate::cloth_touch::{Field, Near, crew, walls};
use engine_core_mesh::noise::perlin;
use engine_core_mesh::v::*;

const LOOK: usize = 6;
const SPREAD: f32 = 4.4;

pub struct Cloth {
    pub weight: f32,
    pub pull: V2,
    pub shear: f32,
    pub bend: V2,
    pub thick: f32,
    pub grip: f32,
}

pub struct Band {
    pub side: String,
    pub wide: f32,
    pub weight: f32,
    pub bend: f32,
    pub roll: f32,
    pub stitch: f32,
}

pub struct Bead {
    pub at: V2,
    pub kg: f32,
    pub wide: f32,
}

pub struct Mess {
    pub loose: f32,
    pub loose_size: V2,
    pub crease: f32,
    pub crease_size: f32,
    pub full: V2,
    pub seed: u32,
}

pub struct Cut {
    pub name: String,
    pub size: V2,
    pub cell: f32,
    pub cloth: Cloth,
    pub first: Vec<V3>,
    pub down: V3,
    pub bands: Vec<Band>,
    pub beads: Vec<Bead>,
    pub mess: Mess,
    pub mat: String,
    pub tris: usize,
    pub turn: bool,
    pub shape: Option<Shape>,
    pub shirr: Option<Shirr>,
    pub counts: Vec<usize>,
}

pub struct Fill {
    pub between: [usize; 2],
    pub loft: f32,
    pub firm: f32,
    pub lump: f32,
    pub lump_size: f32,
    pub edge: f32,
    pub flange: f32,
    pub shear: f32,
}

pub struct Report {
    pub speed: f32,
    pub strain: f32,
    pub inside: usize,
    pub steps: usize,
}

impl Cut {
    fn spread(&self, s: &Shape, net: &mut Net) -> Result<usize, String> {
        let (c, m) = (&self.cloth, &self.mess);
        let (mut patch, pos, own) = Patch::new(s, self.cell, &self.counts, c.pull, c.shear, c.bend).map_err(|e| format!("Panel {}: {e}", self.name))?;
        if let Some(g) = &self.shirr {
            if g.side >= patch.sides.len() {
                return Err(format!("shirr of panel {} names an edge that does not exist", self.name));
            }
            patch.draw_in(g);
        }
        let k = net.lay(slab(pos.len(), c.pull, c.shear, c.bend, c.thick.max(self.cell * 0.7), c.grip, self.cell, net.patches.len()), c.weight, &pos);
        let from = net.sheets[k].from;
        for (i, (uv, a)) in patch.uv.iter().zip(&own).enumerate() {
            let at = from + i;
            net.flat[at] = *uv;
            net.mass[at] = c.weight * a.max(self.cell * self.cell * 0.05);
            net.room[at] = a.max(self.cell * self.cell * 0.05);
            net.slack[0][at] = 1.0 + m.full[0] + m.loose * SPREAD * perlin([uv[0] / m.loose_size[0], uv[1] / m.loose_size[1], 0.3], m.seed);
            for b in &self.bands {
                let near = b.side.parse::<usize>().ok().and_then(|k| patch.sides.get(k)).is_some_and(|l| l.iter().any(|q| { let q = patch.uv[*q as usize]; (q[0] - uv[0]).powi(2) + (q[1] - uv[1]).powi(2) < b.wide * b.wide }));
                if near {
                    net.mass[at] *= b.weight;
                    net.stiff[at] *= b.bend;
                }
            }
        }
        for t in &patch.tris {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let drop = |x: u32, y: u32| { let (p, q) = (patch.uv[x as usize], patch.uv[y as usize]); (q[1] - p[1]) / ((q[0] - p[0]).hypot(q[1] - p[1])).max(1e-9) };
                for (x, y) in [(a, b), (b, a)] {
                    let at = from + x as usize;
                    let now = net.down[at];
                    if drop(x, y) > 0.3 && (now == u32::MAX || drop(x, y) > drop(x, now - from as u32)) {
                        net.down[at] = from as u32 + y;
                    }
                }
            }
        }
        net.patches.push(patch);
        Ok(k)
    }

    pub fn lay(&self, net: &mut Net) -> Result<usize, String> {
        if let Some(s) = &self.shape {
            return self.spread(s, net);
        }
        let (w, h) = ((self.size[0] / self.cell).round() as usize + 1, (self.size[1] / self.cell).round() as usize + 1);
        let (w, h) = (w.max(4), h.max(4));
        let c = &self.cloth;
        let s = Sheet { from: 0, h, w, du: self.size[0] / (w - 1) as f32, dv: self.size[1] / (h - 1) as f32, pull: c.pull, shear: c.shear, bend: c.bend, thick: c.thick.max(self.cell * 0.7), grip: c.grip, patch: None };
        let (du, dv) = (s.du, s.dv);
        let line = crate::cloth_net::Rail::new(&s, "top", 1, &[(0.0, self.first.clone())], self.down, 0.0).keys.remove(0).1;
        let off = norm_or(cross(sub(line[w - 1], line[0]), self.down), Z);
        let pos: Vec<V3> = (0..h * w).map(|o| {
            let (j, i) = (o / w, o % w);
            let shake = if j == 0 { 0.0 } else { 0.0016 * perlin([i as f32 * 0.37, j as f32 * 0.37, 0.5], self.mess.seed + 7) };
            madd(madd(line[i], self.down, dv * j as f32), off, shake)
        }).collect();
        let k = net.lay(s, c.weight, &pos);
        let from = net.sheets[k].from;
        for o in 0..h * w {
            let (u, v, at) = ((o % w) as f32 * du, (o / w) as f32 * dv, from + o);
            for b in &self.bands {
                let d = match b.side.as_str() { "top" => v, "bottom" => self.size[1] - v, "left" => u, _ => self.size[0] - u };
                if d < b.wide {
                    net.mass[at] *= b.weight;
                    net.stiff[at] *= b.bend;
                    let along = matches!(b.side.as_str(), "left" | "right") as usize;
                    net.curl[1 - along][at] += b.roll * (1.0 - d / b.wide).max(0.0).sqrt();
                }
            }
            let m = &self.mess;
            net.slack[0][at] = 1.0 + m.full[0];
            net.slack[1][at] = 1.0 + m.full[1] + m.loose * SPREAD * perlin([u / m.loose_size[0], v / m.loose_size[1], 0.3], m.seed);
            net.curl[0][at] += m.crease * SPREAD * perlin([u / m.crease_size, v / (m.crease_size * 1.4), 1.7], m.seed + 1);
            net.curl[1][at] += m.crease * 0.6 * SPREAD * perlin([u / (m.crease_size * 1.4), v / m.crease_size, 5.1], m.seed + 2);
        }
        for b in &self.beads {
            let near: Vec<usize> = (0..h * w).filter(|o| ((*o % w) as f32 * du - b.at[0]).abs() <= b.wide && ((*o / w) as f32 * dv - b.at[1]).abs() <= b.wide).collect();
            near.iter().for_each(|o| net.mass[from + o] += b.kg / near.len() as f32);
        }
        Ok(k)
    }
}

impl Fill {
    pub fn stuff(&self, net: &mut Net, seed: u32) {
        let (a, b) = (&net.sheets[self.between[0]], &net.sheets[self.between[1]]);
        let (du, dv, w, h) = (a.du, a.dv, a.w.min(b.w), a.h.min(b.h));
        let high = |j: usize, i: usize| {
            let rim = (i.min(w - 1 - i) as f32 * du).min(j.min(h - 1 - j) as f32 * dv);
            let soft = ((rim - self.flange) / self.edge.max(1e-4)).clamp(0.0, 1.0);
            let (u, v) = (i as f32 * du / self.lump_size, j as f32 * dv / self.lump_size);
            let lump = 1.0 + self.lump * 2.0 * (perlin([u, v, 0.1], seed + 31) + 0.5 * perlin([u * 2.1, v * 2.1, 3.1], seed + 32));
            self.loft * (soft * (2.0 - soft)).sqrt() * lump.max(0.2)
        };
        let firm = self.firm * du * dv;
        let (su, sv) = (((self.loft * 0.8 / du) as usize).max(1), ((self.loft * 0.8 / dv) as usize).max(1));
        let (m, o) = (a.at(h / 2, w / 2), b.at(h / 2, w / 2));
        let across = cross(sub(net.point(m + 1), net.point(m)), sub(net.point(m + a.w), net.point(m)));
        let up = dot(sub(net.point(o), net.point(m)), across).signum();
        let mut out = Vec::with_capacity(w * h * 3);
        for j in 0..h {
            for i in 0..w {
                let (p, q, rest) = (a.at(j, i) as u32, b.at(j, i) as u32, high(j, i));
                if rest <= 0.0 {
                    out.push(Tie { a: p, b: q, rest, push: 0.0, pull: 1e8, up: 0.0 });
                    continue;
                }
                out.push(Tie { a: p, b: q, rest, push: firm, pull: firm * 3.0, up });
                if (i + j) % 2 == 1 {
                    continue;
                }
                for (dj, di) in [(0, su as i32), (0, -(su as i32)), (sv as i32, 0), (-(sv as i32), 0)] {
                    let (jj, ii) = (j as i32 + dj, i as i32 + di);
                    if jj < 0 || ii < 0 || jj >= h as i32 || ii >= w as i32 {
                        continue;
                    }
                    let (jj, ii) = (jj as usize, ii as usize);
                    let (tall, flat) = (0.5 * (rest + high(jj, ii)), (di as f32 * du).abs() + (dj as f32 * dv).abs());
                    out.push(Tie { a: p, b: b.at(jj, ii) as u32, rest: (tall * tall + flat * flat).sqrt(), push: firm * self.shear, pull: firm * self.shear, up: 0.0 });
                }
            }
        }
        net.ties.extend(out);
    }
}

pub fn edge(net: &Net, k: usize, side: &str) -> Result<Vec<u32>, String> {
    let s = &net.sheets[k];
    match s.patch {
        Some(p) => side.parse::<usize>().ok().and_then(|i| net.patches[p].sides.get(i)).map(|l| l.iter().map(|v| v + s.from as u32).collect()).ok_or_else(|| format!("Free outlines use a segment number (0 … {}) for the edge, not {side}", net.patches[p].sides.len() - 1)),
        None if ["top", "right", "bottom", "left"].contains(&side) => Ok(s.side(side)),
        None => Err(format!("Edges of rectangular cloth are top, right, bottom or left, not {side}")),
    }
}

pub fn seam(net: &mut Net, a: (usize, &str), b: (usize, &str), turn: bool) -> Result<usize, String> {
    let (ea, mut eb) = (edge(net, a.0, a.1)?, edge(net, b.0, b.1)?);
    if ea.len() != eb.len() {
        return Err(format!("The two sides of the seam have {} and {} points. Edge length divided by cell must match", ea.len(), eb.len()));
    }
    if turn {
        eb.reverse();
    }
    net.ties.extend(ea.iter().zip(&eb).map(|(a, b)| Tie { a: *a, b: *b, rest: 0.0, push: 0.0, pull: 1e8, up: 0.0 }));
    Ok(ea.len())
}

fn rims(net: &Net, clan: &mut [u16]) -> Vec<u8> {
    let mut rim = vec![255u8; net.n()];
    let of = |i: u32| net.sheets.iter().position(|s| (i as usize) < s.from + s.n()).unwrap_or(0);
    for t in net.ties.iter().filter(|t| t.rest <= 0.0) {
        (rim[t.a as usize], rim[t.b as usize]) = (0, 0);
        let (x, y) = (clan[of(t.a)], clan[of(t.b)]);
        clan.iter_mut().filter(|c| **c == y.max(x)).for_each(|c| *c = x.min(y));
    }
    for s in &net.sheets {
        for _ in 0..5 {
            for o in s.from..s.from + s.n() {
                let (j, i) = ((o - s.from) / s.w, (o - s.from) % s.w);
                let near = [(j > 0).then(|| o - s.w), (j + 1 < s.h).then(|| o + s.w), (i > 0).then(|| o - 1), (i + 1 < s.w).then(|| o + 1)];
                let least = near.iter().flatten().map(|n| rim[*n]).min().unwrap_or(255);
                rim[o] = rim[o].min(least.saturating_add(1));
            }
        }
    }
    rim
}

pub fn run(net: &mut Net, fields: &[Field], o: &Run, seconds: f32, keep: &[f32]) -> Result<(Vec<Vec<V3>>, Report), String> {
    let mut clan: Vec<u16> = (0..net.sheets.len() as u16).collect();
    let rim = rims(net, &mut clan);
    let (mut near, team) = (Near::new(net, rim, &clan), crew());
    let mut face = [vec![0f32; net.n()], vec![0f32; net.n()], vec![0f32; net.n()]];
    let steps = (seconds / o.dt).round().max(1.0) as usize;
    let mut out: Vec<Vec<V3>> = vec![Vec::new(); keep.len()];
    let (look, passes) = if net.ties.is_empty() { (LOOK, 1) } else { (LOOK / 2, 2) };
    let mut inside = 0;
    net.hold(0.0);
    let mut patches = std::mem::take(&mut net.patches);
    for s in net.sheets.iter() {
        if let Some(p) = s.patch {
            let held: Vec<u32> = (s.from..s.from + s.n()).filter(|i| net.kin[*i]).map(|i| (i - s.from) as u32).collect();
            patches[p].tether(&held);
        }
    }
    net.patches = patches;
    for s in 0..steps {
        let t = s as f32 * o.dt;
        if net.rails.iter().any(|r| [r.from, r.until].iter().any(|x| *x > t - o.dt * 1.5 && *x < t + o.dt * 0.5)) {
            net.hold(t);
        }
        net.drift(t, o);
        if s % look == 0 {
            near.find(net, team);
            if net.curled || net.ties.iter().any(|t| t.up != 0.0) || fields.iter().any(|f| f.brush > 0.0) {
                line::faces(net, &mut face);
            }
        }
        for k in 0..net.sheets.len() {
            if let Some(p) = net.sheets[k].patch {
                let from = net.sheets[k].from;
                let patches = std::mem::take(&mut net.patches);
                patches[p].solve(net, from, o.dt, 6, s % 2 == 1);
                net.patches = patches;
                continue;
            }
            line::bend_down(net, k, o.dt, &face);
            line::shear(net, k, o.dt);
            line::rows(net, k, o.dt, &face, team);
            line::columns(net, k, o.dt);
        }
        net.tie(o.dt, &face);
        for _ in 0..passes {
            near.part(net, team);
        }
        inside = walls(net, fields, o.ground, t + o.dt, o.dt, &face);
        net.settle(o.dt);
        for (k, at) in keep.iter().enumerate() {
            if out[k].is_empty() && (t + o.dt >= *at || s + 1 == steps) {
                out[k] = (0..net.n()).map(|i| net.point(i)).collect();
            }
        }
        if s % 200 == 0 && !net.speed().is_finite() {
            return Err(format!("The simulation diverged at {t:.2} s. Use a smaller step or start the cloths farther apart"));
        }
    }
    Ok((out, Report { speed: net.speed(), strain: net.strain(), inside, steps }))
}
