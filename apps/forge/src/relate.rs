use crate::ask::{find, head, neighbors, r, rv, span, way};
use crate::script::Core;
use crate::space::World;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, HashSet};

pub fn groups(w: &World, own: &[u32]) -> BTreeMap<String, Vec<u32>> {
    let mine: HashSet<u32> = own.iter().copied().collect();
    let top = if own.is_empty() { String::new() } else { w.sum(own) };
    let deep = top.matches('.').count();
    let mut by: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for i in (0..w.nodes.len() as u32).filter(|i| !mine.contains(i)) {
        let n = w.name(i as usize);
        if n.is_empty() {
            continue;
        }
        let k = if deep > 0 && head(n, deep - 1) == head(&top, deep - 1) { deep } else { 0 };
        by.entry(head(n, k).to_string()).or_default().push(i);
    }
    by
}

fn away(p: V3, lo: V3, hi: V3) -> f32 {
    len([0, 1, 2].map(|k| (lo[k] - p[k]).max(p[k] - hi[k]).max(0.0)))
}

fn told(mut l: Vec<(f32, Value)>, n: usize) -> Value {
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    json!(l.into_iter().take(n).map(|x| x.1).collect::<Vec<_>>())
}

pub fn relate(core: &Core, w: &World, a: &Value) -> Result<Value, ApiError> {
    let how = a["how"].as_str().unwrap_or_default();
    let most = a["n"].as_u64().unwrap_or(12) as usize;
    let within = a["within"].as_f64().map_or(f32::MAX, |x| x as f32);
    if let Some(p) = a["point"].as_array().filter(|l| l.len() == 3) {
        let p = [0, 1, 2].map(|k| p[k].as_f64().unwrap_or(0.0) as f32);
        let first = crate::feel::scene(core).nearest(p, f32::INFINITY);
        let l = groups(w, &[]).into_iter().filter_map(|(k, l)| {
            let (lo, hi) = span(w, &l);
            let d = first.as_ref().filter(|f| dist(f.1, p) >= away(p, lo, hi) - 1e-4 && away(f.1, lo, hi) < 1e-4).map_or(away(p, lo, hi), |f| f.0);
            (d <= within).then(|| (d, json!({"who": k, "gap": r(d), "side": way(sub(mul(add(lo, hi), 0.5), p))})))
        }).collect();
        return Ok(told(l, most));
    }
    let own = find(w, &a["a"])?;
    let (lo, hi) = span(w, &own);
    let eps = dist(lo, hi) * 1e-3 + 1e-4;
    let flat = |l: V3, h: V3| (0..3).step_by(2).all(|k| h[k].min(hi[k]) - l[k].max(lo[k]) > eps * 0.1);
    Ok(match how {
        "nearest" => neighbors(w, &own, a),
        "touching" => {
            let gap = a["gap"].as_f64().unwrap_or(0.001);
            neighbors(w, &own, &json!({"within": gap, "n": most.max(64)}))
        }
        "above" | "below" => {
            let up = how == "above";
            let l = groups(w, &own).into_iter().filter_map(|(k, l)| {
                let (a, b) = span(w, &l);
                let gap = if up { a[1] - hi[1] } else { lo[1] - b[1] };
                (flat(a, b) && gap >= -eps.max((b[1] - a[1]) * 0.08) && gap <= within).then(|| (gap, json!({"who": k, "gap": r(gap.max(0.0)), "side": if up { "up" } else { "down" }})))
            }).collect();
            told(l, most)
        }
        "inside" => {
            let l: Vec<String> = groups(w, &own).into_iter().filter(|(_, l)| {
                let (a, b) = span(w, l);
                (0..3).all(|k| a[k] >= lo[k] - eps && b[k] <= hi[k] + eps)
            }).map(|x| x.0).collect();
            json!(l)
        }
        "between" => {
            let other = find(w, &a["with"])?;
            let (qa, qb) = span(w, &other);
            let k = (0..3).max_by(|x, y| { let g = |k: usize| (qa[k] - hi[k]).max(lo[k] - qb[k]); g(*x).total_cmp(&g(*y)) }).unwrap_or(0);
            let (from, to) = if qa[k] >= hi[k] { (hi[k], qa[k]) } else { (qb[k], lo[k]) };
            if to - from < 1e-4 {
                return Err(ApiError::bad_args(format!("No gap between {} and {}", w.sum(&own), w.sum(&other))));
            }
            let (a, b) = (vmin(lo, qa), vmax(hi, qb));
            let both: Vec<u32> = own.iter().chain(&other).copied().collect();
            let skip: HashSet<u32> = other.iter().copied().collect();
            let l: Vec<String> = groups(w, &both).into_iter().filter(|(_, l)| {
                let (p, q) = span(w, l);
                let c = mul(add(p, q), 0.5);
                !l.iter().any(|i| skip.contains(i)) && (0..3).all(|j| if j == k { c[j] > from && c[j] < to } else { c[j] >= a[j] - eps && c[j] <= b[j] + eps })
            }).map(|x| x.0).collect();
            json!(l)
        }
        x => return Err(ApiError::not_found(format!("Unknown scene relation {x}"))),
    })
}

pub fn boxed(w: &World, l: &[u32]) -> Value {
    let (lo, hi) = span(w, l);
    json!([rv(lo), rv(hi)])
}
