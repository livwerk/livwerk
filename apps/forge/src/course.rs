use crate::args;
use crate::unwrap::rebuild;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;

struct Side {
    n: V3,
    t: V3,
    off: f32,
    s: [f32; 2],
    area: f32,
    many: i32,
    odd: bool,
}

struct Face {
    ob: usize,
    tri: u32,
    p: [V3; 3],
    n: V3,
}

fn sides(faces: &[Face], a: f32, b: f32) -> Vec<Side> {
    let mut out: Vec<Side> = Vec::new();
    for f in faces {
        let area = len(cross(sub(f.p[1], f.p[0]), sub(f.p[2], f.p[0]))) * 0.5;
        let n = norm_or([f.n[0], 0.0, f.n[2]], Z);
        let (t, off) = (cross(Y, n), dot(f.p[0], n));
        let l = f.p.iter().fold([f32::MAX, f32::MIN], |l, p| { let s = dot(*p, t); [l[0].min(s), l[1].max(s)] });
        match out.iter_mut().find(|c| dot(c.n, n) > 0.9976 && (c.off - off).abs() < 0.012) {
            Some(c) => (c.s, c.area) = ([c.s[0].min(l[0]), c.s[1].max(l[1])], c.area + area),
            None => out.push(Side { n, t, off, s: l, area, many: 1, odd: false }),
        }
    }
    out.retain(|c| c.area > a * b * 2.0 && c.s[1] - c.s[0] > a * 0.4);
    out.sort_by(|x, y| y.area.total_cmp(&x.area));
    out
}

fn chain(l: &mut [Side], half: f32, gap: f32) {
    let end = |c: &Side, k: usize| add(mul(c.n, c.off), mul(c.t, c.s[k]));
    let next: Vec<Option<usize>> = (0..l.len()).map(|i| (0..l.len()).filter(|j| *j != i).map(|j| (dist(end(&l[i], 1), end(&l[j], 0)), j)).filter(|x| x.0 < 0.07).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)).collect();
    let mut into = vec![false; l.len()];
    next.iter().flatten().for_each(|j| into[*j] = true);
    let fit = |c: &Side| ((c.s[1] - c.s[0] + gap) / half).round().max(1.0) as i32;
    l.iter_mut().for_each(|c| c.many = fit(c));
    let mut done = vec![false; l.len()];
    let order: Vec<usize> = (0..l.len()).filter(|i| !into[*i]).chain(0..l.len()).collect();
    for s in order {
        if done[s] {
            continue;
        }
        let mut run = vec![s];
        done[s] = true;
        let mut shut = false;
        while let Some(j) = next[run[run.len() - 1]] {
            if done[j] {
                shut = j == s;
                break;
            }
            done[j] = true;
            run.push(j);
        }
        if shut && (run.iter().map(|i| l[*i].many + 1).sum::<i32>()) % 2 != 0 {
            let wide = run.iter().copied().max_by(|a, b| (l[*a].s[1] - l[*a].s[0]).total_cmp(&(l[*b].s[1] - l[*b].s[0]))).unwrap_or(s);
            let want = (l[wide].s[1] - l[wide].s[0] + gap) / half;
            l[wide].many += if want > l[wide].many as f32 { 1 } else { -1 };
        }
        let mut odd = false;
        for i in run {
            l[i].odd = odd;
            odd = (l[i].many + odd as i32) % 2 == 0;
        }
    }
}

pub fn lay(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let ids = args::strs(a, "ids");
    for g in a["mats"].as_array().into_iter().flatten() {
        let mat = args::s(g, "mat", "");
        let Some([tw, th]) = st.tiles.get(mat).copied() else { continue };
        let (w, h, shift, gap) = (args::f(g, "w", 240.0) / 1000.0, args::f(g, "h", 80.0) / 1000.0, args::f(g, "shift", 0.0), args::f(g, "gap", 0.0) / 1000.0);
        let (w, h) = (tw / (tw / w).round().max(1.0), th / (th / h).round().max(1.0));
        let mut faces: Vec<Face> = Vec::new();
        for (i, id) in ids.iter().enumerate() {
            let Some(o) = st.objs.peek(id) else { continue };
            let Some(k) = o.mesh.mats.iter().position(|m| m == mat) else { continue };
            for t in (0..o.mesh.nt()).filter(|t| o.mesh.tri_mat[*t] as usize == k) {
                let p = o.mesh.tri_pos(t).map(|p| o.xf.point(p));
                let n = norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), Y);
                if n[1].abs() < 0.35 {
                    faces.push(Face { ob: i, tri: t as u32, p, n });
                }
            }
        }
        let mut all = sides(&faces, w, h);
        if all.is_empty() {
            continue;
        }
        let half = if shift > 0.02 && shift < 0.98 { w * shift } else { w };
        chain(&mut all, half, gap);
        let low = faces.iter().flat_map(|f| f.p).map(|p| p[1]).fold(f32::MAX, f32::min);
        let mut by: Vec<(Vec<u32>, Vec<[V2; 3]>)> = vec![Default::default(); ids.len()];
        for f in &faces {
            let mid = mul(add(add(f.p[0], f.p[1]), f.p[2]), 1.0 / 3.0);
            let far = |c: &Side| (dot(mid, c.n) - c.off).abs() + { let s = dot(mid, c.t); (c.s[0] - s).max(s - c.s[1]).max(0.0) } + (1.0 - dot(f.n, c.n)) * 0.2;
            let Some(c) = all.iter().filter(|c| dot(c.n, f.n) > 0.35).min_by(|x, y| far(x).total_cmp(&far(y))).filter(|c| far(c) < 0.4) else { continue };
            let k = (half * c.many as f32 - gap) / (c.s[1] - c.s[0]);
            let from = gap * 0.5 + if c.odd { half } else { 0.0 };
            by[f.ob].0.push(f.tri);
            by[f.ob].1.push(f.p.map(|p| [(from + (dot(p, c.t) - c.s[0]) * k) / tw, -(p[1] - low) / th]));
        }
        for (id, (tris, uv)) in ids.iter().zip(by) {
            if tris.is_empty() {
                continue;
            }
            let o = st.obj_mut(id)?;
            let mut whole: Vec<[V2; 3]> = (0..o.mesh.nt()).map(|t| o.mesh.tri(t).map(|v| o.mesh.uv[v])).collect();
            tris.iter().zip(uv).for_each(|(t, q)| whole[*t as usize] = q);
            o.mesh = rebuild(&o.mesh, &(0..whole.len() as u32).collect::<Vec<_>>(), &whole, false);
        }
    }
    Ok(json!({}))
}
