use crate::quant::Src;
use crate::sight::{Eye, Shots, Skin};
use crate::split::Tri;
use std::collections::HashMap;
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};

const ERRORS: [f32; 9] = [0.002, 0.004, 0.008, 0.016, 0.032, 0.064, 0.128, 0.256, 0.512];
const SHARES: [f32; 8] = [0.6, 0.45, 0.33, 0.24, 0.17, 0.11, 0.06, 0.03];
const TURNS: [f32; 3] = [0.05, 0.2, 0.6];
const FEW: usize = 450;
const LEAST: usize = 12;
const MOST: usize = 5;
const SAVE: usize = 300;
const VERSION: u64 = 5;
const TAIL: f32 = 3.5;
pub const LOOSE: f32 = 4.0;

pub struct Rung {
    pub error: f32,
    pub tris: Vec<Tri>,
    pub gap: f32,
}

struct Shape {
    flat: Vec<f32>,
    attrs: [Vec<f32>; 3],
    guard: Vec<SimplifyVertex>,
    top: Vec<u32>,
}

impl Shape {
    fn new(src: &Src, from: usize) -> Shape {
        let attrs = TURNS.map(|t| (0..src.pos.len()).flat_map(|i| {
            let (n, u, c) = (src.nrm[i], src.uv[i], src.color[i].map(|x| x as f32 / 255.0));
            [n[0] * t, n[1] * t, n[2] * t, u[0] * 0.4, u[1] * 0.4, c[0] * 0.3, c[1] * 0.3, c[2] * 0.3]
        }).collect());
        Shape { flat: src.pos.iter().flatten().copied().collect(), attrs, guard: vec![SimplifyVertex::None; src.pos.len()], top: src.levels[from].iter().flatten().copied().collect() }
    }

    fn shrink(&self, want: usize, turn: usize) -> Option<Vec<Tri>> {
        let adapter = VertexDataAdapter::new(meshopt::typed_to_bytes(&self.flat), 12, 0).ok()?;
        let got = meshopt::simplify_with_attributes_and_locks(&self.top, &adapter, &self.attrs[turn], &[1.0; 8], 8 * 4, &self.guard, want * 3, 1.0, SimplifyOptions::Prune, None);
        Some(got.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect())
    }
}

fn gap(eyes: &[Eye], whole: &[Shots], src: &Src, skin: &Skin, l: &[Tri], stop: f32) -> f32 {
    let mut worst = 0f32;
    for (e, w) in eyes.iter().zip(whole) {
        let (mean, tail) = e.gaps(w, &e.see(src, skin, l));
        worst = worst.max(mean).max(tail / TAIL);
        if worst > stop {
            break;
        }
    }
    worst
}

fn apart_by(src: &Src, from: usize, l: &[Tri]) -> f32 {
    use glam::Vec3;
    const PROBES: usize = 1500;
    let at = |i: u32| Vec3::from(src.pos[i as usize]);
    let (lo, hi) = l.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |(a, b), i| (a.min(at(*i)), b.max(at(*i))));
    let cell = ((hi - lo).max_element() / 40.0).max(1e-5);
    let key = |p: Vec3| ((p - lo) / cell).to_array().map(|x| x.floor() as i32);
    let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
    for (k, t) in l.iter().enumerate() {
        let p = t.map(at);
        let (a, b) = (key(p[0].min(p[1]).min(p[2])), key(p[0].max(p[1]).max(p[2])));
        for x in a[0]..=b[0] { for y in a[1]..=b[1] { for z in a[2]..=b[2] { grid.entry([x, y, z]).or_default().push(k as u32) } } }
    }
    let mut used: Vec<u32> = src.levels[from].iter().flatten().copied().collect();
    used.sort_unstable();
    used.dedup();
    let mut far: Vec<f32> = used.iter().step_by((used.len() / PROBES).max(1)).map(|v| {
        let p = at(*v);
        let c = key(p);
        let mut best = f32::MAX;
        for r in 0..48i32 {
            for x in -r..=r { for y in -r..=r { for z in -r..=r {
                if x.abs().max(y.abs()).max(z.abs()) != r { continue }
                for k in grid.get(&[c[0] + x, c[1] + y, c[2] + z]).into_iter().flatten() {
                    best = best.min(crate::finer::nearest(p, l[*k as usize].map(at)));
                }
            } } }
            if best.sqrt() <= r as f32 * cell {
                break;
            }
        }
        best.sqrt()
    }).collect();
    far.sort_by(f32::total_cmp);
    far.get(far.len() * 99 / 100).copied().unwrap_or(0.0)
}

pub fn climb(src: &Src, skin: &Skin, from: usize, (above, below): (f32, f32), loose: f32) -> Vec<Rung> {
    if src.levels[from].len() < FEW {
        return Vec::new();
    }
    let shape = Shape::new(src, from);
    let mut out: Vec<Rung> = Vec::new();
    let mut now = src.levels[from].len();
    let mut turns = vec![0, 1, 2];
    for e in ERRORS.iter().map(|e| e / src.scale.max(1e-6)).filter(|e| *e > above && *e < below) {
        let eyes = Eye::spots(src, 1.0 / e);
        let whole: Vec<Shots> = eyes.iter().map(|x| x.see(src, skin, &src.levels[from])).collect();
        let mut best: Option<Rung> = None;
        let (mut lo, mut hi) = (0, SHARES.len());
        while lo < hi {
            let mid = if best.is_none() && lo == 0 && hi == SHARES.len() { 1 } else { (lo + hi) / 2 };
            let want = (now as f32 * SHARES[mid]) as usize;
            let tries = if turns.len() > 1 && out.is_empty() && lo == 0 { 3 } else { 1 };
            let made = if want < LEAST { None } else { turns.iter().take(tries).filter_map(|t| shape.shrink(want, *t).map(|l| (*t, l))).filter(|(_, l)| !l.is_empty() && l.len() * 20 <= want * 23).map(|(t, l)| (gap(&eyes, &whole, src, skin, &l, loose), t, l)).min_by(|a, b| a.0.total_cmp(&b.0)) };
            match made.filter(|m| m.0 <= loose) {
                Some((gap, t, tris)) => {
                    turns.sort_by_key(|x| (*x != t) as u8);
                    best = Some(Rung { error: e, tris, gap });
                    lo = mid + 1;
                }
                None => hi = mid,
            }
        }
        if let Some(mut b) = best {
            now = b.tris.len();
            b.error = b.error.max(apart_by(src, from, &b.tris)).max(out.last().map_or(0.0, |r| r.error * 1.05));
            if b.error < below {
                out.push(b);
            }
        }
    }
    let mut last = src.levels[from].len();
    out.retain(|r| { let ok = last - r.tris.len().min(last) >= SAVE; if ok { last = r.tris.len(); } ok });
    while out.len() > MOST {
        let top = src.levels[from].len() as f32;
        let cost = |k: usize| { let before = if k == 0 { top } else { out[k - 1].tris.len() as f32 }; before / out[k].tris.len() as f32 };
        let k = (0..out.len() - 1).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(0);
        out.remove(k);
    }
    out
}

pub fn relevel(src: &mut Src, skin: &Skin, own: bool, loose: f32) -> Vec<Rung> {
    let first = src.errors.iter().skip(1).copied().find(|e| *e > 0.0).unwrap_or(f32::MAX);
    let mut all = climb(src, skin, 0, (0.0, if own { first * 0.7 } else { f32::MAX }), loose);
    let mut kept = vec![(0.0, src.levels[0].clone())];
    kept.extend(all.iter().map(|r| (r.error, r.tris.clone())));
    let last = src.levels.len() - 1;
    if own && last > 0 {
        kept.extend((1..=last).map(|k| (src.errors[k], src.levels[k].clone())));
        let far = climb(src, skin, last, (src.errors[last] * 1.4, f32::MAX), loose);
        kept.extend(far.iter().map(|r| (r.error, r.tris.clone())));
        all.extend(far);
    }
    (src.errors, src.levels) = kept.into_iter().unzip();
    all
}

fn key(src: &Src, skin: &Skin, own: bool, loose: f32) -> String {
    let mut b: Vec<u8> = VERSION.to_le_bytes().to_vec();
    b.push(own as u8);
    let mut add = |x: &[f32]| x.iter().for_each(|v| b.extend(v.to_le_bytes()));
    add(&[loose, src.scale]);
    add(&skin.tint);
    add(&[skin.gloss]);
    add(&src.errors);
    src.pos.iter().for_each(|p| add(p));
    src.nrm.iter().for_each(|p| add(p));
    src.uv.iter().for_each(|p| add(p));
    b.extend(src.color.iter().flatten());
    src.levels.iter().for_each(|l| { b.extend((l.len() as u32).to_le_bytes()); l.iter().flatten().for_each(|i| b.extend(i.to_le_bytes())) });
    if let Some(t) = skin.tex.get(3).or(skin.tex.last()) {
        b.extend(&t.data);
    }
    engine_assets::fmesh::wire::hex(engine_assets::fmesh::wire::digest(&b))
}

fn kept(path: &std::path::Path, n: usize) -> Option<(Vec<f32>, Vec<Vec<Tri>>)> {
    let b = std::fs::read(path).ok()?;
    let mut words = b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
    let count = words.next()? as usize;
    let (mut errors, mut levels) = (Vec::new(), Vec::new());
    for _ in 0..count.min(64) {
        errors.push(f32::from_bits(words.next()?));
        let len = words.next()? as usize;
        if len > b.len() / 12 {
            return None;
        }
        let l: Vec<Tri> = (0..len).map(|_| Some([words.next()?, words.next()?, words.next()?])).collect::<Option<_>>()?;
        if l.iter().flatten().any(|i| *i as usize >= n) {
            return None;
        }
        levels.push(l);
    }
    (levels.len() == count && !levels.is_empty()).then_some((errors, levels))
}

pub fn apart(src: &Src) -> bool {
    let mut top = vec![false; src.pos.len()];
    src.levels[0].iter().flatten().for_each(|v| top[*v as usize] = true);
    src.levels.windows(2).any(|w| w[1].len() > w[0].len()) || src.levels[1..].iter().any(|l| l.len() < 2 || l.iter().flatten().any(|v| !top[*v as usize]))
}

fn trim(src: &mut Src, held: &[f32]) {
    let most = if held.len() > 1 { 2 } else { match src.levels[0].len() { 0..2500 => 1, 2500..10_000 => 2, 10_000..40_000 => 3, _ => 4 } };
    loop {
        let free: Vec<usize> = (1..src.levels.len()).filter(|k| !held.contains(&src.errors[*k])).collect();
        if free.len() <= most {
            return;
        }
        let ratio = |k: usize| if k + 1 < src.levels.len() { src.levels[k - 1].len() as f32 / src.levels[k].len().max(1) as f32 } else { f32::MAX };
        let k = free.into_iter().min_by(|a, b| ratio(*a).total_cmp(&ratio(*b))).unwrap_or(1);
        src.levels.remove(k);
        src.errors.remove(k);
    }
}

pub fn cached(src: &mut Src, skin: &Skin, own: bool, loose: f32, dir: Option<&std::path::Path>) -> bool {
    let held = if own { src.errors.clone() } else { vec![0.0] };
    let hit = full(src, skin, own, loose, dir);
    trim(src, &held);
    hit
}

fn full(src: &mut Src, skin: &Skin, own: bool, loose: f32, dir: Option<&std::path::Path>) -> bool {
    let path = dir.map(|d| d.join("ladder").join(key(src, skin, own, loose)));
    if let Some((errors, levels)) = path.as_deref().and_then(|p| kept(p, src.pos.len())) {
        (src.errors, src.levels) = (errors, levels);
        return true;
    }
    relevel(src, skin, own, loose);
    if let Some(p) = path {
        let mut b: Vec<u8> = (src.levels.len() as u32).to_le_bytes().to_vec();
        for (e, l) in src.errors.iter().zip(&src.levels) {
            b.extend(e.to_le_bytes());
            b.extend((l.len() as u32).to_le_bytes());
            l.iter().flatten().for_each(|i| b.extend(i.to_le_bytes()));
        }
        let new = p.with_extension(format!("{:?}", std::thread::current().id()).replace(['(', ')'], ""));
        if p.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&new, &b).is_ok() {
            let _ = std::fs::rename(&new, &p);
        }
    }
    false
}

pub fn probe(src: &Src, skin: &Skin, own: bool) {
    let gaps: Vec<f32> = (1..src.levels.len()).filter(|k| src.errors[*k] > 0.0).map(|k| {
        let eyes = Eye::spots(src, 1.0 / src.errors[k]);
        let whole: Vec<Shots> = eyes.iter().map(|x| x.see(src, skin, &src.levels[0])).collect();
        (gap(&eyes, &whole, src, skin, &src.levels[k], f32::MAX) * 10.0).round() / 10.0
    }).collect();
    println!("  现有 {:?} 误差毫米 {:?} 差 {gaps:?}", src.levels.iter().map(Vec::len).collect::<Vec<_>>(), src.errors.iter().map(|e| (e * 1e4).round() / 10.0).collect::<Vec<_>>());
    for loose in [2.5, 4.0, 6.0] {
        let t = std::time::Instant::now();
        let first = src.errors.iter().skip(1).copied().find(|e| *e > 0.0).unwrap_or(f32::MAX);
        let mut l = climb(src, skin, 0, (0.0, if own { first * 0.7 } else { f32::MAX }), loose);
        let last = src.levels.len() - 1;
        if own && last > 0 {
            l.extend(climb(src, skin, last, (src.errors[last] * 1.4, f32::MAX), loose));
        }
        println!("  许差 {loose}:{} 用 {:.1} 秒", l.iter().map(|r| format!("{} 毫米 {} 面({:.1})", r.error * 1e3, r.tris.len(), r.gap)).collect::<Vec<_>>().join("、"), t.elapsed().as_secs_f32());
    }
}
