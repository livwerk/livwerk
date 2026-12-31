use super::Low;
use super::place::{Piece, place};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, HashMap};

pub struct Sheet {
    pub uv: Vec<Vec<V2>>,
    pub dense: f32,
    pub plots: Vec<Plot>,
    pub calm: HashMap<(usize, u32), bool>,
}

#[derive(Clone, Copy)]
pub struct Plot {
    pub at: [u32; 2],
    pub item: usize,
    pub tri: usize,
    pub ao: f32,
}

pub const PLOT: u32 = 8;
type Key = (usize, u16, u8);

pub struct Item<'a> {
    pub low: &'a Low,
    pub gain: f32,
    pub open: &'a [f32],
    pub ao: &'a [f32],
    pub plain: &'a [bool],
    pub under: &'a [u16],
    pub tints: &'a [[f32; 5]],
}

struct Chart {
    item: usize,
    ids: Vec<u32>,
    flat: Vec<V2>,
    tint: [f32; 5],
    area: f32,
    plot: Option<usize>,
}

fn off(a: &[f32; 5], b: &[f32; 5]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt()
}

fn slim(p: &[V2]) -> f32 {
    (0..8).map(|k| {
        let (s, c) = (k as f32 * std::f32::consts::PI / 8.0).sin_cos();
        let (a, b) = p.iter().map(|q| q[0] * c + q[1] * s).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        b - a
    }).fold(f32::MAX, f32::min)
}

fn clusters(charts: &[Chart]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..charts.len()).collect();
    order.sort_by(|a, b| charts[*b].area.total_cmp(&charts[*a].area).then(a.cmp(b)));
    let mut heads: Vec<[f32; 5]> = Vec::new();
    let near = |t: &[f32; 5], heads: &[[f32; 5]]| (0..heads.len()).map(|k| (k, off(t, &heads[k]))).min_by(|a, b| a.1.total_cmp(&b.1));
    for i in &order {
        if near(&charts[*i].tint, &heads).is_none_or(|h| h.1 > 0.14 && heads.len() < 14) {
            heads.push(charts[*i].tint);
        }
    }
    let mut rank = vec![usize::MAX; heads.len()];
    let mut now = 0;
    for r in 0..heads.len() {
        rank[now] = r;
        now = (0..heads.len()).filter(|k| rank[*k] == usize::MAX).min_by(|a, b| off(&heads[*a], &heads[now]).total_cmp(&off(&heads[*b], &heads[now]))).unwrap_or(now);
    }
    charts.iter().map(|c| near(&c.tint, &heads).map_or(0, |h| rank[h.0])).collect()
}

pub fn lay(items: &[Item], size: u32, pad: u32, texel: f32) -> Option<Sheet> {
    let (mut twins, mut home): (Vec<(usize, u32, Vec<u32>)>, HashMap<(usize, u32), usize>) = Default::default();
    let mut charts: Vec<Chart> = Vec::new();
    let mut own: Vec<Vec<[u32; 3]>> = Vec::new();
    let mut plots: Vec<Plot> = Vec::new();
    let mut plot_of: HashMap<Key, usize> = HashMap::new();
    for (k, x) in items.iter().enumerate() {
        let low = x.low;
        let mut by: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        low.chart.iter().enumerate().for_each(|(t, c)| by.entry(*c).or_default().push(t));
        for (c, tris) in by {
            let mut at: BTreeMap<u32, u32> = BTreeMap::new();
            let (mut ids, mut faces) = (Vec::new(), Vec::new());
            for t in &tris {
                faces.push(low.mesh.tri(*t).map(|v| *at.entry(v as u32).or_insert_with(|| { ids.push(v as u32); ids.len() as u32 - 1 })));
            }
            let (of, _) = low.like[c as usize];
            if of != c {
                twins.push((k, of, ids));
                continue;
            }
            home.insert((k, c), charts.len());
            let wide = |t: &usize| len(low.mesh.face_normal(*t));
            let area: f32 = tris.iter().map(wide).sum::<f32>().max(1e-20);
            let seen = tris.iter().map(|t| x.open[*t] * wide(t)).sum::<f32>() / area;
            let tint = tris.iter().fold([0.0; 5], |s, t| { let q = x.tints[x.under[*t] as usize]; std::array::from_fn(|i| s[i] + q[i] * wide(t) / area) });
            let k2 = x.gain * (seen / 0.5).clamp(0.05, 1.0).powf(0.3);
            let turn: f32 = faces.iter().map(|t| { let p = t.map(|i| low.flat[ids[i as usize] as usize]); (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]) }).sum();
            let side = if turn < 0.0 { -k2 } else { k2 };
            let flat: Vec<V2> = ids.iter().map(|v| { let p = low.flat[*v as usize]; [p[0] * side, p[1] * k2] }).collect();
            let (least, most) = tris.iter().map(|t| x.ao[*t]).fold((1f32, 0f32), |(a, b), v| (a.min(v), b.max(v)));
            let one = x.under[tris[0]];
            let calm = tris.iter().all(|t| x.plain[*t] && x.under[*t] == one) && most - least < 0.16;
            let plot = (calm || slim(&flat) < texel * 2.0).then(|| {
                let ao = tris.iter().map(|t| x.ao[*t] * wide(t)).sum::<f32>() / area;
                *plot_of.entry((k, one, (ao * 16.0).round() as u8)).or_insert_with(|| {
                    let tri = tris.iter().copied().max_by(|a, b| wide(a).total_cmp(&wide(b))).unwrap_or(tris[0]);
                    plots.push(Plot { at: [0; 2], item: k, tri, ao: (ao * 16.0).round() / 16.0 });
                    plots.len() - 1
                })
            });
            charts.push(Chart { item: k, ids, flat, tint, area: area * k2 * k2, plot });
            own.push(faces);
        }
    }
    let row = (size / PLOT) as usize;
    plots.iter_mut().enumerate().for_each(|(i, p)| p.at = [(i % row) as u32 * PLOT, size - pad * 4 - PLOT * (i / row) as u32 - PLOT]);
    let kept = plots.len().div_ceil(row) as u32 * PLOT + if plots.is_empty() { 0 } else { pad * 8 };
    let group = clusters(&charts);
    let drawn: Vec<usize> = (0..charts.len()).filter(|i| charts[*i].plot.is_none()).collect();
    let pieces: Vec<Piece> = drawn.iter().map(|i| Piece::new(&charts[*i].flat, &own[*i], group[*i])).collect();
    let (spots, dense) = if pieces.is_empty() { (Vec::new(), size as f32) } else { place(&pieces, size, size.checked_sub(kept)?, pad)? };
    let mut uv: Vec<Vec<V2>> = items.iter().map(|x| vec![[0.0; 2]; x.low.mesh.nv()]).collect();
    for c in &charts {
        let Some(p) = c.plot.map(|p| &plots[p]) else { continue };
        let (lo, hi) = c.flat.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]));
        let k = (PLOT / 2) as f32 / (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-9);
        for (v, q) in c.ids.iter().zip(&c.flat) {
            uv[c.item][*v as usize] = [0, 1].map(|i| (p.at[i] as f32 + (PLOT / 4) as f32 + (q[i] - lo[i]) * k) / size as f32);
        }
    }
    for (c, l) in drawn.iter().map(|i| &charts[*i]).zip(&spots) {
        for (v, q) in c.ids.iter().zip(&c.flat) {
            uv[c.item][*v as usize] = [((q[0] * l[0] - q[1] * l[1]) * dense + l[2]) / size as f32, ((q[0] * l[1] + q[1] * l[0]) * dense + l[3]) / size as f32];
        }
    }
    for (k, of, ids) in twins {
        let Some(c) = home.get(&(k, of)) else { continue };
        for (v, w) in ids.iter().zip(&charts[*c].ids) {
            uv[k][*v as usize] = uv[k][*w as usize];
        }
    }
    let calm = home.iter().map(|(k, c)| (*k, charts[*c].plot.is_some())).collect();
    Some(Sheet { uv, dense, plots, calm })
}
