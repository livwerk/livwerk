use crate::args;
use crate::sew_panel::{area, delaunay, inside, poly_len, resample, seg_dist};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_base::fm;
use engine_core_mesh::v::V2;

fn unit(d: V2) -> V2 {
    let l = fm::sqrtf(d[0] * d[0] + d[1] * d[1]).max(1e-12);
    [d[0] / l, d[1] / l]
}

fn inward(l: &[V2]) -> Vec<(V2, f32)> {
    let n = l.len();
    (0..n).map(|i| {
        let (a, b, c) = (l[(i + n - 1) % n], l[i], l[(i + 1) % n]);
        let (p, q) = (unit([b[0] - a[0], b[1] - a[1]]), unit([c[0] - b[0], c[1] - b[1]]));
        let m = unit([-(p[1] + q[1]), p[0] + q[0]]);
        (m, (m[0] * -q[1] + m[1] * q[0]).max(0.5))
    }).collect()
}

fn away(q: V2, a: V2, b: V2) -> V2 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let k = (((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-20)).clamp(0.0, 1.0);
    unit([q[0] - a[0] - d[0] * k, q[1] - a[1] - d[1] * k])
}

fn plan(a: &Value) -> Result<Value, ApiError> {
    let mut l: Vec<V2> = a["line"].as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()? as f32, p[1].as_f64()? as f32])).collect();
    if l.len() < 3 {
        return Err(args::bad("line", "needs at least three points", &a["line"]));
    }
    if area(&l) < 0.0 {
        l.reverse();
    }
    let (cell, rim) = (args::f(a, "cell", 0.0015).max(1e-5), args::f(a, "rim", 0.0006).max(1e-6));
    let step = args::f(a, "step", cell).max(1e-5);
    l.push(l[0]);
    let n = ((poly_len(&l) / step) as usize).clamp(8, 6000);
    let mut ring = resample(&l, n + 1);
    ring.pop();
    let deep: Vec<f32> = [0.0, 0.14, 0.42, 1.0].iter().map(|k| k * rim).collect();
    let way = inward(&ring);
    let rings: Vec<Vec<V2>> = deep.iter().map(|by| ring.iter().zip(&way).map(|(b, (m, k))| [b[0] + m[0] * by / k, b[1] + m[1] * by / k]).collect()).collect();
    let core = &rings[rings.len() - 1];
    if area(core) <= 0.0 {
        return Err(args::bad("rim", "is wider than the part. Use a smaller value", &a["rim"]));
    }
    let mut pts: Vec<[f32; 5]> = rings.iter().zip(&deep).flat_map(|(r, d)| r.iter().zip(&way).map(move |(p, (m, _))| [p[0], p[1], *d, m[0], m[1]])).collect();
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in core {
        for k in 0..2 {
            (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]));
        }
    }
    let mut flat = core.clone();
    let dy = cell * 0.866_025_4;
    for j in 0..((hi[1] - lo[1]) / dy) as usize + 1 {
        let (y, x0) = (lo[1] + dy * (j as f32 + 0.5), lo[0] + if j % 2 == 0 { cell * 0.5 } else { cell });
        for i in 0..((hi[0] - x0).max(0.0) / cell) as usize + 1 {
            let q = [x0 + cell * i as f32, y];
            if !inside(core, q) {
                continue;
            }
            let (at, far) = (0..n).map(|b| (b, seg_dist(q, core[b], core[(b + 1) % n]))).fold((0, f32::MAX), |m, x| if x.1 < m.1 { x } else { m });
            if far > 0.55 * step.min(cell) {
                let g = away(q, core[at], core[(at + 1) % n]);
                flat.push(q);
                pts.push([q[0], q[1], rim + far, g[0], g[1]]);
            }
        }
    }
    let base = (rings.len() - 1) * n;
    let mut tris: Vec<[usize; 3]> = Vec::new();
    for r in 0..rings.len() - 1 {
        for i in 0..n {
            let (a, b) = (r * n + i, r * n + (i + 1) % n);
            tris.extend([[a, b, a + n], [b, b + n, a + n]]);
        }
    }
    let p: Vec<[f64; 2]> = flat.iter().map(|q| [q[0] as f64, q[1] as f64]).collect();
    for t in delaunay(&p) {
        let c = [(flat[t[0]][0] + flat[t[1]][0] + flat[t[2]][0]) / 3.0, (flat[t[0]][1] + flat[t[1]][1] + flat[t[2]][1]) / 3.0];
        if inside(core, c) {
            tris.push(t.map(|i| i + base));
        }
    }
    Ok(json!({"pts": pts, "tris": tris, "rim": n}))
}

pub fn register(reg: &mut Registry) {
    reg.command("press.plan", "把平面轮廓铺成网:边上三圈跟着轮廓走,里面是匀的格子;每个点带离边多远、往里是哪边", |_, a| plan(a)).open().inner();
}
