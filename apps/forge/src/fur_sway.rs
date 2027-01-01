use crate::fur::{Fur, KNOTS};
use crate::fur_cast::{Shapes, skin};
use crate::fur_comb::Curve;
use crate::ray::Bvh;
use crate::reel_cast::Cast;
use engine_api::ApiError;
use engine_core_base::fm;
use engine_core_mesh::noise;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

type Small = [[i16; 3]; KNOTS - 1];

pub struct Sway {
    fps: f32,
    unit: f32,
    keys: Vec<Vec<Small>>,
    pub most: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub wind: V3,
    pub gust: f32,
    pub stiff: f32,
    pub drag: f32,
}

const FPS: f32 = 60.0;
const KEEP: usize = 2;
const PART: usize = 30;

impl Sway {
    pub fn at(&self, t: f32, seats: &[Xf]) -> Vec<Curve> {
        let q = (t * self.fps).clamp(0.0, (self.keys.len() - 1) as f32);
        let i = q as usize;
        let (a, b, k) = (&self.keys[i], &self.keys[(i + 1).min(self.keys.len() - 1)], q - i as f32);
        let read = |c: &[i16; 3]| c.map(|x| x as f32 * self.unit);
        seats.iter().enumerate().map(|(g, s)| core::array::from_fn(|j| if j == 0 { [0.0; 3] } else { s.dir(lerp(read(&a[g][j - 1]), read(&b[g][j - 1]), k)) })).collect()
    }
}

struct Wall {
    at: usize,
    id: String,
    tree: Bvh,
    tris: Vec<[V3; 3]>,
    soft: bool,
}

struct Hold {
    x: Xf,
    back: Option<Xf>,
}

impl Wall {
    fn new(c: &Cast, at: usize, shapes: &Shapes) -> Wall {
        let id = c.ids[at].clone();
        let m = c.st.objs[&id].whole();
        let soft = shapes.contains_key(&id);
        let mut w = Wall { at, id, tree: Bvh::build(&[]), tris: Vec::new(), soft };
        w.shape(&m.idx, shapes.get(&w.id).map_or(&m.pos, |s| &s.0));
        w
    }

    fn shape(&mut self, idx: &[u32], pos: &[V3]) {
        self.tris = idx.chunks_exact(3).filter(|t| t.iter().all(|i| (*i as usize) < pos.len())).map(|t| [pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]]).collect();
        self.tree = Bvh::build(&self.tris);
    }

    fn push(&self, h: &Hold, root: V3, p: V3, gap: f32) -> Option<V3> {
        let back = h.back.as_ref()?;
        let (a, b) = (back.point(root), back.point(p));
        let far = dist(a, b);
        if far < 1e-9 {
            return None;
        }
        let d = mul(sub(b, a), 1.0 / far);
        let hit = self.tree.hit(a, d, 0.0, far + gap)?;
        let t = &self.tris[hit.tri as usize];
        let n = norm_or(cross(sub(t[1], t[0]), sub(t[2], t[0])), Y);
        let n = match (dot(n, d) > 0.0, self.soft) {
            (true, false) => return None,
            (true, true) => mul(n, -1.0),
            _ => n,
        };
        let deep = gap - dot(sub(b, madd(a, d, hit.t)), n);
        (deep > 0.0).then(|| h.x.point(madd(b, n, deep)))
    }
}

struct Guide {
    p: [V3; KNOTS],
    v: [V3; KNOTS],
}

fn breeze(air: &Air, p: V3, t: f32) -> V3 {
    let far = len(air.wind);
    if far < 1e-4 {
        return [0.0; 3];
    }
    let q = madd(mul(p, 5.0), air.wind, -2.2 * t);
    let k = 1.0 + air.gust * 1.6 * noise::perlin(q, 11);
    let side = mul([noise::perlin(add(q, [7.3, 0.0, 1.9]), 12), noise::perlin(add(q, [1.1, 5.2, 0.0]), 13), noise::perlin(add(q, [0.0, 3.7, 8.4]), 14)], air.gust * 0.5 * far);
    add(mul(air.wind, k.max(0.0)), side)
}

fn stride(g: &mut Guide, seat: &Xf, goal: &Curve, long: f32, freq: f32, wet: f32, air: &Air, t: f32, h: f32, walls: &[(&Wall, Hold)], gap: f32) {
    let was = g.p;
    let root = seat.t;
    g.p[0] = root;
    let wind = breeze(air, root, t);
    for k in 1..KNOTS {
        let s = k as f32 / (KNOTS - 1) as f32;
        let w = 2.0 * fm::PIF * freq * (1.75 - s) * (1.0 - 0.45 * wet);
        let damp = 0.22 + 0.5 * air.drag + 0.5 * wet;
        let to = madd(root, goal[k], long);
        let push = mul(wind, 13.0 * s * (1.0 - 0.7 * wet));
        let force = add(mul(sub(to, g.p[k]), w * w), push);
        let v = mul(madd(g.v[k], force, h), 1.0 / (1.0 + 2.0 * damp * w * h + w * w * h * h));
        g.p[k] = madd(was[k], v, h);
    }
    for pass in 0..2 {
        for k in 1..KNOTS {
            let step = dist(goal[k], goal[k - 1]) * long;
            let mut d = sub(g.p[k], g.p[k - 1]);
            let least = 0.05 * long * len(goal[KNOTS - 1]) * (k as f32 / KNOTS as f32);
            let high = dot(sub(madd(g.p[k - 1], norm_or(d, seat.z), step), root), seat.z);
            if high < least {
                d = madd(norm_or(d, seat.z), seat.z, (least - high) / step.max(1e-9));
            }
            g.p[k] = madd(g.p[k - 1], norm_or(d, seat.z), step);
            if pass == 0 {
                for (w, h) in walls {
                    if let Some(p) = w.push(h, root, g.p[k], gap) {
                        g.p[k] = p;
                    }
                }
            }
        }
    }
    for k in 0..KNOTS {
        g.v[k] = mul(sub(g.p[k], was[k]), 1.0 / h);
    }
}

fn close(a: (V3, V3), b: (V3, V3)) -> bool {
    (0..3).all(|k| a.0[k] <= b.1[k] && b.0[k] <= a.1[k])
}

fn around(l: &[V3], more: f32) -> (V3, V3) {
    let (lo, hi) = l.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (vmin(a, *p), vmax(b, *p)));
    (sub(lo, [more; 3]), add(hi, [more; 3]))
}

pub fn run(f: &Fur, c: &Cast, secs: f32, air: &Air) -> Result<Sway, ApiError> {
    let w = &f.want;
    let freq = (2.0 + 13.0 * air.stiff) * (0.014 / w.length).powf(0.35).clamp(0.3, 2.5);
    let spot: BTreeMap<&str, usize> = c.ids.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let frames = (secs * FPS).ceil() as usize + 1;
    let body = |t: f32| -> Result<(Vec<V3>, Shapes, Vec<Xf>), ApiError> {
        let (at, shapes) = (c.at(t), c.shapes(t)?);
        Ok((skin(c.st, f, &shapes, &|id| spot.get(id).map_or(Xf::ID, |i| at[*i])), shapes, at))
    };
    let (rest, shapes, _) = body(0.0)?;
    let mut reach = around(&rest, w.length * 1.3);
    for k in 0..(secs * 4.0) as usize {
        let (l, h) = around(&body(k as f32 / 4.0)?.0, w.length * 1.3);
        reach = (vmin(reach.0, l), vmax(reach.1, h));
    }
    let mine: Vec<&str> = f.on.iter().map(|x| x.0.as_str()).collect();
    let mut walls: Vec<Wall> = (0..c.ids.len()).filter(|i| !mine.contains(&c.ids[*i].as_str()) && !c.st.furs.contains_key(&c.ids[*i]) && !c.st.sprays.contains_key(&c.ids[*i]) && c.st.objs[&c.ids[*i]].mesh.nt() * c.st.objs[&c.ids[*i]].copies() < 250_000).filter(|i| shapes.contains_key(&c.ids[*i]) || c.stirs(*i) || close(c.box_of(*i), reach)).map(|i| Wall::new(c, i, &shapes)).collect();
    let (many, gap) = (f.guides.len(), 0.6 * w.width);
    let mut state: Vec<Guide> = Vec::new();
    let (mut keys, mut most): (Vec<Vec<Small>>, f32) = (Vec::new(), 0.0);
    let unit = w.length * 1.6 / 32767.0;
    let mut last: Vec<Xf> = Vec::new();
    for k in 0..frames {
        let t = k as f32 / FPS;
        let (pos, shapes, at) = body(t)?;
        let seats = f.reins.at(&pos, &f.ride.normals(&pos));
        let wet = w.wet_at(t).clamp(0.0, 1.0);
        for l in walls.iter_mut().filter(|l| l.soft) {
            if let Some(s) = shapes.get(&l.id) {
                l.shape(&c.st.objs[&l.id].mesh.idx, &s.0);
            }
        }
        let span = around(&pos, w.length * 1.3);
        let near: Vec<(&Wall, Hold)> = walls.iter().filter_map(|l| {
            let x = at[l.at];
            let (lo, hi) = l.tree.bounds();
            let b = around(&(0..8).map(|k| x.point([0, 1, 2].map(|a| if k >> a & 1 == 0 { lo[a] } else { hi[a] }))).collect::<Vec<V3>>(), 0.0);
            (x.det().abs() > 1e-9 && close(b, span)).then(|| (l, Hold { x, back: x.inverse() }))
        }).collect();
        let goals: Vec<Curve> = crate::par::rows(many.div_ceil(PART) as u32, &|r| (r as usize * PART..((r as usize + 1) * PART).min(many)).map(|i| f.drift(&seats[i], i, wet)).collect::<Vec<Curve>>()).into_iter().flatten().collect();
        if k == 0 {
            state = (0..many).map(|i| Guide { p: core::array::from_fn(|j| madd(seats[i].t, goals[i][j], f.guides[i].long)), v: [[0.0; 3]; KNOTS] }).collect();
            last.clone_from(&seats);
        }
        let runs = if k == 0 { 40 } else { 2 };
        let cells: Vec<std::sync::Mutex<&mut [Guide]>> = state.chunks_mut(PART).map(std::sync::Mutex::new).collect();
        let marks = crate::par::rows(cells.len() as u32, &|r| {
            let mut part = cells[r as usize].lock().unwrap_or_else(|e| e.into_inner());
            let mut top = 0f32;
            for (j, g) in part.iter_mut().enumerate() {
                let i = r as usize * PART + j;
                for q in 1..=runs {
                    let m = if k == 0 { 1.0 } else { q as f32 / runs as f32 };
                    let (a, b) = (&last[i], &seats[i]);
                    let seat = Xf { x: lerp(a.x, b.x, m), y: lerp(a.y, b.y, m), z: lerp(a.z, b.z, m), t: lerp(a.t, b.t, m) };
                    stride(g, &seat, &goals[i], f.guides[i].long, freq, wet, air, t, 1.0 / (FPS * 2.0), &near, gap);
                }
                if k == 0 {
                    g.v = [[0.0; 3]; KNOTS];
                }
                let n = KNOTS - 1;
                top = top.max(dist(g.p[n], madd(g.p[0], goals[i][n], f.guides[i].long)) / w.length);
            }
            top
        });
        drop(cells);
        most = marks.into_iter().fold(most, f32::max);
        last = seats;
        if k % KEEP == 0 {
            keys.push(state.iter().zip(&last).zip(&f.guides).map(|((g, s), own)| core::array::from_fn(|j| {
                let d = mul(sub(g.p[j + 1], g.p[0]), 1.0 / (own.long * unit));
                [dot(d, s.x), dot(d, s.y), dot(d, s.z)].map(|x| x.clamp(-32767.0, 32767.0) as i16)
            })).collect());
        }
    }
    Ok(Sway { fps: FPS / KEEP as f32, unit, keys, most })
}
