use crate::ask::{r, span};
use crate::solid::Put;
use crate::space::World;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, HashMap};

pub struct Loop {
    pub pts: Vec<V2>,
    pub shut: bool,
}

pub fn cut(p: &Put, u: usize, at: f32) -> Vec<Loop> {
    if p.lo[u] > at || p.hi[u] < at {
        return Vec::new();
    }
    let (v, w) = [(2, 1), (0, 2), (0, 1)][u];
    let e = (p.size() * 1e-5).max(1e-6);
    let key = |q: V2| [(q[0] / e).round() as i64, (q[1] / e).round() as i64];
    let mut segs: Vec<(V2, V2)> = Vec::new();
    for t in &p.s.tris {
        let q = t.map(|x| p.x.point(x));
        let s = q.map(|x| x[u] - at);
        let up = s.map(|x| x >= 0.0);
        if up[0] == up[1] && up[1] == up[2] {
            continue;
        }
        let mut ends: Vec<V2> = Vec::with_capacity(2);
        for k in 0..3 {
            let (a, b) = (k, (k + 1) % 3);
            if up[a] != up[b] {
                let f = s[a] / (s[a] - s[b]);
                ends.push([q[a][v] + (q[b][v] - q[a][v]) * f, q[a][w] + (q[b][w] - q[a][w]) * f]);
            }
        }
        let n = cross(sub(q[1], q[0]), sub(q[2], q[0]));
        let d = [ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]];
        if d[0] * n[w] - d[1] * n[v] < 0.0 {
            ends.swap(0, 1);
        }
        segs.push((ends[0], ends[1]));
    }
    let mut from: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
    segs.iter().enumerate().for_each(|(i, s)| from.entry(key(s.0)).or_default().push(i));
    let mut used = vec![false; segs.len()];
    let mut out = Vec::new();
    for i in 0..segs.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut pts = vec![segs[i].0, segs[i].1];
        let first = key(segs[i].0);
        let mut shut = key(segs[i].1) == first;
        while !shut {
            let end = key(pts[pts.len() - 1]);
            let next = (-1..=1).flat_map(|a| (-1..=1).map(move |b| [end[0] + a, end[1] + b])).filter_map(|k| from.get(&k)).flatten().find(|j| !used[**j]).copied();
            let Some(j) = next else { break };
            used[j] = true;
            pts.push(segs[j].1);
            let k = key(segs[j].1);
            shut = (k[0] - first[0]).abs() <= 1 && (k[1] - first[1]).abs() <= 1;
        }
        if shut {
            pts.pop();
        }
        out.push(Loop { pts, shut });
    }
    out
}

pub fn area(l: &[V2]) -> f32 {
    (0..l.len()).map(|i| { let (a, b) = (l[i], l[(i + 1) % l.len()]); a[0] * b[1] - a[1] * b[0] }).sum::<f32>() * 0.5
}

pub fn thin(l: &[V2], e: f32) -> Vec<V2> {
    if l.len() < 4 {
        return l.to_vec();
    }
    let off = |p: V2, a: V2, b: V2| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-18)).clamp(0.0, 1.0);
        ((p[0] - a[0] - d[0] * t).powi(2) + (p[1] - a[1] - d[1] * t).powi(2)).sqrt()
    };
    let far = (0..l.len()).max_by(|a, b| { let q = |i: usize| (l[i][0] - l[0][0]).powi(2) + (l[i][1] - l[0][1]).powi(2); q(*a).total_cmp(&q(*b)) }).unwrap_or(0);
    let ring: Vec<V2> = l.iter().chain([&l[0]]).copied().collect();
    let mut keep = vec![false; ring.len()];
    keep[0] = true;
    keep[far] = true;
    let mut todo = vec![(0, far), (far, ring.len() - 1)];
    while let Some((a, b)) = todo.pop() {
        if let Some(k) = (a + 1..b).max_by(|x, y| off(ring[*x], ring[a], ring[b]).total_cmp(&off(ring[*y], ring[a], ring[b])))
            && off(ring[k], ring[a], ring[b]) > e
        {
            keep[k] = true;
            todo.extend([(a, k), (k, b)]);
        }
    }
    (0..l.len()).filter(|i| keep[*i]).map(|i| l[i]).collect()
}

pub fn axis(a: &Value, lo: V3, hi: V3) -> Result<(usize, f32), ApiError> {
    let u = match a["axis"].as_str().unwrap_or("y") {
        "x" | "left" | "right" => 0,
        "y" | "up" | "down" | "top" => 1,
        "z" | "front" | "back" => 2,
        x => return Err(ApiError::bad_args(format!("Section axis must be \"x\", \"y\" or \"z\", got {x}"))),
    };
    let at = match &a["at"] {
        Value::Null => (lo[u] + hi[u]) * 0.5,
        Value::String(s) => lo[u] + (hi[u] - lo[u]) * s.trim_end_matches('%').parse::<f32>().map_err(|_| ApiError::bad_args(format!("Section position takes meters or a percentage such as \"50%\", got {s}")))? / 100.0,
        v => v.as_f64().unwrap_or(0.0) as f32,
    };
    if at < lo[u] || at > hi[u] {
        return Err(ApiError::bad_args(format!("The section at {} misses the part, which spans {} to {}", r(at), r(lo[u]), r(hi[u]))));
    }
    Ok((u, at))
}

pub fn section(w: &World, l: &[u32], a: &Value) -> Result<Value, ApiError> {
    let (lo, hi) = span(w, l);
    let (u, at) = axis(a, lo, hi)?;
    let mut by: BTreeMap<&str, (f32, V2, V2, Vec<Vec<V2>>)> = BTreeMap::new();
    for i in l {
        for c in cut(&w.nodes[*i as usize].put, u, at) {
            let e = by.entry(w.name(*i as usize)).or_insert((0.0, [f32::MAX; 2], [f32::MIN; 2], Vec::new()));
            for p in &c.pts {
                (0..2).for_each(|k| (e.1[k], e.2[k]) = (e.1[k].min(p[k]), e.2[k].max(p[k])));
            }
            if c.shut {
                e.0 += area(&c.pts);
            }
            e.3.push(c.pts);
        }
    }
    let many = by.len();
    let mut l: Vec<_> = by.into_iter().collect();
    l.sort_by(|a, b| b.1.0.abs().total_cmp(&a.1.0.abs()));
    let all = l.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), x| ([a[0].min(x.1.1[0]), a[1].min(x.1.1[1])], [b[0].max(x.1.2[0]), b[1].max(x.1.2[1])]));
    let full = a["full"] == true;
    let near = ((all.1[0] - all.0[0]).max(all.1[1] - all.0[1]) * 0.004).max(5e-4);
    let two = |p: V2| p.map(r);
    let parts: Vec<Value> = l.iter().take(if full { 200 } else { 10 }).enumerate().map(|(k, (n, x))| {
        let mut j = json!({"who": n, "area": r(x.0.abs()), "lo": two(x.1), "hi": two(x.2)});
        if k < 3 || full {
            let mut loops = x.3.clone();
            loops.sort_by(|a, b| area(b).abs().total_cmp(&area(a).abs()));
            j["loops"] = json!(loops.iter().take(if full { 50 } else { 3 }).map(|l| { let mut t = thin(l, near); let mut e = near; while t.len() > 24 && !full { e *= 1.6; t = thin(l, e); } t.into_iter().map(two).collect::<Vec<_>>() }).collect::<Vec<_>>());
        }
        j
    }).collect();
    let (name, plane) = [("x", ["z", "y"]), ("y", ["x", "z"]), ("z", ["x", "y"])][u];
    let mut j = json!({"axis": name, "at": r(at), "plane": plane, "lo": two(all.0), "hi": two(all.1), "parts": parts});
    if many > parts.len() {
        j["more"] = json!(many - parts.len());
    }
    Ok(j)
}
