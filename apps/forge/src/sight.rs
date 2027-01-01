use crate::ask::{find, r};
use crate::cam::Cam;
use crate::space::{World, bare};
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use engine_core_trace::bvh::{Bvh as Tree, recip};
use std::collections::{BTreeMap, HashSet};

pub fn cam_of(w: &World, a: &Value) -> Result<(Cam, f32), ApiError> {
    let aspect = a["aspect"].as_f64().unwrap_or(16.0 / 9.0) as f32;
    let c = &a["cam"];
    if let Some(v) = c.as_str() {
        return crate::cam::named(v, w.lo, w.hi, aspect).map(|c| (c, aspect));
    }
    let n: Vec<f32> = c.as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
    if n.len() < 10 {
        return Err(ApiError::bad_args("Give the camera as { look: part, from: \"front\" } (same as shot), or \"iso\", \"top\", \"az30el20\""));
    }
    let (fwd, up) = (norm_or([n[3], n[4], n[5]], Z), norm_or([n[6], n[7], n[8]], Y));
    let right = norm_or(cross(up, fwd), X);
    Ok((Cam { pos: [n[0], n[1], n[2]], fwd, right, up: cross(fwd, right), tan_half: n[9], ortho: None }, aspect))
}

const H: u32 = 180;

pub fn visible(w: &World, a: &Value) -> Result<Value, ApiError> {
    let (cam, aspect) = cam_of(w, a)?;
    let wide = (H as f32 * aspect).round() as u32;
    let far = dist(w.lo, w.hi) * 20.0 + 1000.0;
    let aim: Option<Vec<u32>> = if a["a"].is_null() { None } else { Some(find(w, &a["a"])?) };
    let own: HashSet<u32> = aim.iter().flatten().copied().collect();
    let tree = aim.as_ref().map(|l| Tree::build(&l.iter().map(|i| (w.nodes[*i as usize].put.lo, w.nodes[*i as usize].put.hi)).collect::<Vec<_>>()));
    let rows = crate::par::rows(H, &|y| {
        (0..wide).map(|x| {
            let (o, d) = cam.ray((x as f32 + 0.5) / wide as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / H as f32 * 2.0, aspect);
            let could = match (&aim, &tree) {
                (Some(l), Some(t)) => {
                    let mut best = None;
                    t.walk_from(o, recip(d), 1e-4, far, |k, far| {
                        let h = w.nodes[l[k as usize] as usize].put.hit(o, d, 1e-4, far)?;
                        best = Some(());
                        Some(h.0)
                    });
                    best?;
                    true
                }
                _ => false,
            };
            w.cast(o, d, 1e-4, far, |_| true).map(|h| (h.1, could))
        }).collect::<Vec<_>>()
    });
    let all = (wide * H) as f32;
    let deep = a["deep"].as_u64().unwrap_or(0) as usize;
    let mut seen: BTreeMap<&str, (u32, [f32; 4])> = BTreeMap::new();
    let mut over: BTreeMap<&str, u32> = BTreeMap::new();
    let (mut could, mut did, mut frame) = (0u32, 0u32, [1f32, 1.0, 0.0, 0.0]);
    for (y, l) in rows.iter().enumerate() {
        for (x, h) in l.iter().enumerate().filter_map(|(x, h)| h.map(|h| (x, h))) {
            let n = w.name(h.0 as usize);
            let key = n.match_indices('.').nth(deep).map_or(n, |c| &n[..c.0]);
            let (u, v) = (x as f32 / wide as f32, y as f32 / H as f32);
            let grow = |b: &mut [f32; 4]| *b = [b[0].min(u), b[1].min(v), b[2].max(u + 1.0 / wide as f32), b[3].max(v + 1.0 / H as f32)];
            if aim.is_none() {
                let e = seen.entry(key).or_insert((0, [1.0, 1.0, 0.0, 0.0]));
                e.0 += 1;
                grow(&mut e.1);
            } else if h.1 {
                could += 1;
                grow(&mut frame);
                if own.contains(&h.0) { did += 1 } else { *over.entry(key).or_default() += 1 }
            }
        }
    }
    let two = |b: [f32; 4]| b.map(|x| (x as f64 * 100.0).round() / 100.0);
    if aim.is_some() {
        if could == 0 {
            return Ok(json!({"seen": 0, "why": "out of frame"}));
        }
        let mut l: Vec<(&str, u32)> = over.into_iter().collect();
        l.sort_by(|a, b| b.1.cmp(&a.1));
        let hide: Vec<Value> = l.iter().take(5).map(|(n, c)| json!([n, r(*c as f32 / could as f32)])).collect();
        return Ok(json!({"seen": r(did as f32 / could as f32), "share": r(did as f32 / all), "box": two(frame), "behind": hide}));
    }
    let many = seen.len();
    let mut l: Vec<_> = seen.into_iter().collect();
    l.sort_by(|a, b| b.1.0.cmp(&a.1.0));
    let sees: HashSet<&str> = l.iter().map(|x| x.0).collect();
    let mut lost: BTreeMap<&str, usize> = BTreeMap::new();
    let heads: HashSet<&str> = w.names.iter().map(|n| n.match_indices('.').nth(deep).map_or(n.as_str(), |c| &n[..c.0])).collect();
    heads.iter().filter(|n| !sees.contains(*n)).for_each(|n| *lost.entry(bare(n)).or_default() += 1);
    let hidden: Vec<String> = lost.into_iter().take(16).map(|(n, c)| if c > 1 { format!("{n}×{c}") } else { n.to_string() }).collect();
    Ok(json!({"sees": l.iter().take(a["n"].as_u64().unwrap_or(16) as usize).map(|(n, (c, b))| json!([n, r(*c as f32 / all), two(*b)])).collect::<Vec<_>>(), "count": many, "unseen": hidden}))
}
