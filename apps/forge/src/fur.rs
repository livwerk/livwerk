use crate::grow::rnd;
use crate::kd::Kd;
use crate::ride::{Anchor, Ride};
use engine_core_mesh::Mesh;
use engine_core_mesh::noise;
use engine_core_mesh::v::*;
use engine_core_trace::Feel;

pub const KNOTS: usize = 7;
pub const MOST: usize = 900_000;

#[derive(Clone, Debug)]
pub struct Want {
    pub length: f32,
    pub density: f32,
    pub width: f32,
    pub vary: f32,
    pub fluff: f32,
    pub frizz: f32,
    pub curl: f32,
    pub clump: f32,
    pub wisps: f32,
    pub ruffle: f32,
    pub lean: f32,
    pub droop: f32,
    pub comb: V3,
    pub taper: f32,
    pub root: V3,
    pub tip: V3,
    pub shade: f32,
    pub wet: Vec<[f32; 2]>,
    pub gap: f32,
    pub seed: u32,
    pub feel: Feel,
}

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub thick: f32,
    pub long: f32,
    pub root: V3,
    pub tip: V3,
}

pub struct Marks {
    kd: Kd,
    list: Vec<Mark>,
}

#[derive(Clone, Copy, Debug)]
pub struct Root {
    pub long: f32,
    pub guide: [u32; 3],
    pub pull: [f32; 3],
    pub clump: u32,
    pub herd: u32,
    pub tint: [[u8; 3]; 2],
}

#[derive(Clone)]
pub struct Guide {
    pub long: f32,
    pub comb: V2,
}

#[derive(Clone)]
pub struct Fur {
    pub on: Vec<(String, usize)>,
    pub want: Want,
    pub mat: String,
    pub rest: Mesh,
    pub ride: Ride,
    pub roots: Vec<Root>,
    pub reins: Ride,
    pub guides: Vec<Guide>,
    pub clumps: usize,
    pub herds: usize,
    pub sway: Option<std::sync::Arc<crate::fur_sway::Sway>>,
    pub soak: Option<std::sync::Arc<crate::fur_soak::Soak>>,
}

pub fn d3(p: V3) -> [f64; 3] {
    p.map(|x| x as f64)
}

impl Marks {
    pub fn new(pts: &[V3], list: Vec<Mark>) -> Marks {
        Marks { kd: Kd::new(&pts.iter().map(|p| d3(*p)).collect::<Vec<_>>()), list }
    }

    fn at(&self, p: V3) -> Mark {
        let l = self.kd.knn(d3(p), 3);
        let w: Vec<f32> = l.iter().map(|x| 1.0 / (x.0 as f32 + 1e-12)).collect();
        let all: f32 = w.iter().sum();
        l.iter().zip(w).fold(Mark { thick: 0.0, long: 0.0, root: [0.0; 3], tip: [0.0; 3] }, |s, ((_, i), w)| {
            let (m, k) = (&self.list[*i as usize], w / all);
            Mark { thick: s.thick + m.thick * k, long: s.long + m.long * k, root: madd(s.root, m.root, k), tip: madd(s.tip, m.tip, k) }
        })
    }
}

pub struct Spread {
    cum: Vec<f64>,
    pub area: f64,
}

impl Spread {
    pub fn new(m: &Mesh) -> Spread {
        let mut area = 0f64;
        let cum = (0..m.nt()).map(|t| { area += len(m.face_normal(t)) as f64 * 0.5; area }).collect();
        Spread { cum, area }
    }

    pub fn pick(&self, k: u32, seed: u32) -> Anchor {
        let q = |a: f64, i: u32| { let x = rnd(seed, i) as f64 + a * (k as f64 + 1.0); x - x.floor() };
        let r = q(0.819_172_513_396_164_4, 0) * self.area;
        let t = self.cum.partition_point(|c| *c < r).min(self.cum.len() - 1);
        let (u, v) = (rnd(seed ^ 0x1f3, k * 2), rnd(seed ^ 0x1f3, k * 2 + 1));
        let s = u.sqrt();
        Anchor { tri: t as u32, w: [1.0 - s, s * (1.0 - v), s * v], off: [0.0; 3] }
    }
}

fn near(kd: &Kd, p: V3, n: usize) -> ([u32; 3], [f32; 3]) {
    let l = kd.knn(d3(p), n.min(3));
    let far = l.last().map_or(1.0, |x| x.0) * 1.3 + 1e-18;
    let mut out = ([l[0].1; 3], [0f32; 3]);
    for (i, x) in l.iter().enumerate() {
        (out.0[i], out.1[i]) = (x.1, (1.0 - x.0 / far).powi(2) as f32);
    }
    let all: f32 = out.1.iter().sum();
    out.1 = if all > 0.0 { out.1.map(|w| w / all) } else { [1.0, 0.0, 0.0] };
    out
}

pub struct Shy {
    bvh: crate::ray::Bvh,
    tris: Vec<[V3; 3]>,
    reach: f32,
}

impl Shy {
    pub fn new(l: &[Mesh]) -> Option<Shy> {
        let tris: Vec<[V3; 3]> = l.iter().flat_map(|m| (0..m.nt()).map(|t| m.tri_pos(t))).collect();
        (!tris.is_empty()).then(|| Shy { bvh: crate::ray::Bvh::build(&tris), tris, reach: 1e3 })
    }

    pub fn away(&self, p: V3) -> f32 {
        self.bvh.nearest(p, self.reach).map_or(self.reach, |(t, q, d2)| {
            let x = &self.tris[t as usize];
            let out = dot(cross(sub(x[1], x[0]), sub(x[2], x[0])), sub(p, q)) >= 0.0;
            if out { d2.sqrt() } else { -d2.sqrt() }
        })
    }
}

pub struct Ground<'a> {
    pub on: Vec<(String, usize)>,
    pub rest: Mesh,
    pub marks: Option<Marks>,
    pub clear: Option<Shy>,
    pub own: &'a [Option<Shy>],
}

pub fn grow(g: Ground, want: Want, mat: &str) -> Result<Fur, String> {
    let spread = Spread::new(&g.rest);
    if spread.area <= 0.0 {
        return Err("The surface has no area".into());
    }
    let count = (spread.area * want.density as f64) as usize;
    if count > MOST {
        return Err(format!("{count} strands are too many (the limit is {MOST}). Lower density, or set width and let density follow"));
    }
    let count = count.max(64);
    let bare = Ride::on(&g.rest, Vec::new());
    let nrm = bare.normals(&g.rest.pos);
    let ends: Vec<usize> = g.on.iter().scan(0, |s, x| { *s += x.1; Some(*s) }).collect();
    let feel = |a: &Anchor| -> Option<(V3, Mark)> {
        let p = bare.seat(a, &g.rest.pos, &nrm).t;
        let mut m = g.marks.as_ref().map_or(Mark { thick: 1.0, long: 1.0, root: want.root, tip: want.tip }, |m| m.at(p));
        let me = ends.partition_point(|e| *e <= g.rest.tri(a.tri as usize)[0]);
        if g.own.iter().enumerate().any(|(i, s)| i != me && s.as_ref().is_some_and(|s| s.away(p) < 0.0)) {
            return None;
        }
        if let Some(s) = &g.clear {
            let d = s.away(p) - want.gap;
            if d <= 0.0 {
                return None;
            }
            m.long *= (0.3 + 0.7 * (d / (0.55 * want.length)).min(1.0)).min(1.0);
        }
        Some((p, m))
    };
    const RUN: usize = 2048;
    let sow = |many: usize, seed: u32, sift: bool| -> Vec<(Anchor, V3, Mark, u32)> {
        crate::par::rows(many.div_ceil(RUN) as u32, &|r| (r as usize * RUN..((r as usize + 1) * RUN).min(many)).filter_map(|k| {
            let a = spread.pick(k as u32, seed);
            let (p, m) = feel(&a)?;
            (!sift || rnd(seed ^ 0x51, k as u32) < m.thick).then_some((a, p, m, k as u32))
        }).collect::<Vec<_>>()).into_iter().flatten().collect()
    };
    let reins = sow((count / 60).clamp(240, 3600), want.seed ^ 0x77, false);
    let sown = sow(count, want.seed, true);
    if sown.is_empty() || reins.is_empty() {
        return Err("No strand is left: the mask or the parts in clear cover the whole surface".into());
    }
    let tufts = |size: f64| ((spread.area / (size * want.length as f64).powi(2)) as usize).clamp(1, sown.len());
    let (clumps, herds) = (tufts(0.25), tufts(0.5));
    let tree = |l: &[(Anchor, V3, Mark, u32)]| Kd::new(&l.iter().map(|x| d3(x.1)).collect::<Vec<_>>());
    let (by_rein, by_clump, by_herd) = (tree(&reins), tree(&sown[..clumps]), tree(&sown[..herds]));
    let roots = crate::par::rows(sown.len().div_ceil(RUN) as u32, &|r| (r as usize * RUN..((r as usize + 1) * RUN).min(sown.len())).map(|i| {
        let (_, p, m, k) = &sown[i];
        let at = |j: u32| rnd(want.seed ^ 0x2f1, k * 4 + j);
        let clump = if i < clumps { i as u32 } else { by_clump.knn(d3(*p), 1)[0].1 };
        let patch = 0.5 + 0.5 * noise::fbm(mul(*p, 1.0 / (want.length * 2.5)), 2, 2.0, 0.5, want.seed);
        let swell = 1.0 + 0.5 * want.ruffle * noise::fbm(mul(*p, 0.3 / want.length), 2, 2.0, 0.5, want.seed ^ 0x35);
        let wisp = if at(0) > 0.965 { 1.18 + 1.5 * want.wisps * at(0x40) } else { 1.0 };
        let long = m.long * swell * (1.0 - want.vary * (0.65 * at(1).powf(1.6) + 0.35 * patch)) * wisp;
        let lit = 1.0 + want.shade * (0.9 * (at(2) - 0.5) + 0.8 * (rnd(want.seed ^ 0x99, clump) - 0.5) + 0.5 * (patch - 0.5));
        let warm = want.shade * 0.25 * (at(3) - 0.5);
        let tone = |c: V3| engine_core_trace::coat::code([c[0] * lit * (1.0 + warm), c[1] * lit, c[2] * lit * (1.0 - warm)]);
        let (guide, pull) = near(&by_rein, *p, 3);
        Root { long: long.max(0.02), guide, pull, clump, herd: if i < herds { i as u32 } else { by_herd.knn(d3(*p), 1)[0].1 }, tint: [tone(m.root), tone(m.tip)] }
    }).collect::<Vec<Root>>()).into_iter().flatten().collect();
    let guides = reins.iter().map(|(a, _, m, _)| {
        let s = bare.seat(a, &g.rest.pos, &nrm);
        let stir = |k: u32| 1.3 * want.ruffle * noise::fbm(mul(s.t, 0.35 / want.length), 2, 2.0, 0.5, want.seed ^ k);
        Guide { long: m.long, comb: [dot(want.comb, s.x) + stir(0x61), dot(want.comb, s.y) + stir(0x62)] }
    }).collect();
    let of = |l: &[(Anchor, V3, Mark, u32)]| Ride::on(&g.rest, l.iter().map(|x| x.0).collect());
    Ok(Fur { on: g.on, mat: mat.into(), ride: of(&sown), reins: of(&reins), roots, guides, clumps, herds, want, rest: g.rest, sway: None, soak: None })
}

impl Fur {
    pub fn depth(&self) -> Vec<f32> {
        let w = &self.want;
        let mut sum = vec![(0f32, 0f32); self.rest.nv()];
        for (a, r) in self.ride.list.iter().zip(&self.roots) {
            for (v, k) in self.rest.tri(a.tri as usize).into_iter().zip(a.w) {
                sum[v] = (sum[v].0 + r.long * k, sum[v].1 + k);
            }
        }
        let high = w.length * (1.0 - 0.55 * w.lean);
        sum.into_iter().map(|(s, k)| if k > 0.0 { high * s / k } else { 0.0 }).collect()
    }
}

impl Want {
    pub fn wet_at(&self, t: f32) -> f32 {
        let l = &self.wet;
        let i = l.partition_point(|k| k[0] <= t);
        match (i.checked_sub(1).map(|i| l[i]), l.get(i)) {
            (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * ((t - a[0]) / (b[0] - a[0]).max(1e-6)),
            (Some(a), None) => a[1],
            (None, Some(b)) => b[1],
            _ => 0.0,
        }
    }
}
