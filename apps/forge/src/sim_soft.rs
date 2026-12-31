use crate::sim::num;
use engine_api::Value;
use engine_core_mesh::v::*;

pub fn gusts(pos: &[V3], vel: &[V3], tris: &[[u32; 3]], wind: V3, gust: f32, t: f32, k: f32) -> Vec<V3> {
    let mut push = vec![[0f32; 3]; pos.len()];
    for f in tris {
        let [a, b, c] = f.map(|k| k as usize);
        let area = mul(cross(sub(pos[b], pos[a]), sub(pos[c], pos[a])), 0.5);
        let size = len(area);
        if size < 1e-12 {
            continue;
        }
        let nn = mul(area, 1.0 / size);
        let p = pos[a];
        let puff = 1.0 + gust * 1.6 * engine_core_mesh::noise::perlin([p[0] * 1.3 - t * 1.7 * wind[0].signum(), p[1] * 1.3 + t * 0.6, p[2] * 1.3 - t * 1.4], 5);
        let rel = sub(mul(wind, puff), mul(add(add(vel[a], vel[b]), vel[c]), 1.0 / 3.0));
        let force = mul(nn, dot(rel, nn) * len(rel).max(0.6) * size * 0.75);
        let dv = mul(force, k / 3.0);
        [a, b, c].iter().for_each(|i| push[*i] = add(push[*i], dv));
    }
    push
}

pub fn held(pos: &[V3], hold: &Value) -> Vec<(usize, V3)> {
    let (lo, hi) = pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let big = dist(lo, hi);
    let mut out: Vec<(usize, V3)> = Vec::new();
    for h in hold.as_array().into_iter().flatten() {
        if h["corners"] == true {
            let mut axes = [0usize, 1, 2];
            axes.sort_by(|a, b| (hi[*b] - lo[*b]).total_cmp(&(hi[*a] - lo[*a])));
            let edge = |p: &V3, k: usize| (p[k] - lo[k]).min(hi[k] - p[k]) < (hi[k] - lo[k]) * 0.03;
            out.extend(pos.iter().enumerate().filter(|(_, p)| edge(p, axes[0]) && edge(p, axes[1])).map(|(i, p)| (i, *p)));
        } else if h["dir"].is_array() {
            let d = num(h, "dir");
            let top = pos.iter().map(|p| dot(*p, d)).fold(f32::MIN, f32::max);
            out.extend(pos.iter().enumerate().filter(|(_, p)| dot(**p, d) > top - big * 0.008).map(|(i, p)| (i, *p)));
        } else {
            let q = num(h, "at");
            let near = pos.iter().map(|p| dist(*p, q)).fold(f32::MAX, f32::min);
            out.extend(pos.iter().enumerate().filter(|(_, p)| dist(**p, q) <= near + big * 0.012).map(|(i, p)| (i, *p)));
        }
    }
    out.sort_by_key(|x| x.0);
    out.dedup_by_key(|x| x.0);
    out
}
