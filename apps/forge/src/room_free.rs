use crate::ask::{r, rv, span};
use crate::mass::Body;
use crate::script::Core;
use crate::space::World;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::HashSet;

struct Level {
    y: f32,
    room: Vec<f32>,
    who: Vec<u32>,
}

fn levels(b: &Body, host: &HashSet<u32>, lo: V3, hi: V3, cell: f32, n: [usize; 2], tall: f32) -> Vec<Level> {
    let far = hi[1] - lo[1] + tall + 1.0;
    let columns = crate::par::rows(n[1] as u32, &|z| {
        (0..n[0]).map(|x| {
            let at = [lo[0] + (x as f32 + 0.5) * cell, 0.0, lo[2] + (z as f32 + 0.5) * cell];
            let (mut y, mut out) = (hi[1] + tall + 0.5, Vec::new());
            for _ in 0..48 {
                let Some((t, nrm, i)) = b.cast([at[0], y, at[2]], [0.0, -1.0, 0.0], y - lo[1] + 0.01) else { break };
                let top = y - t;
                if nrm[1] > 0.97 && host.contains(&b.name[i as usize]) {
                    let p = [at[0], top + 2e-4, at[2]];
                    if b.deep(p, None) <= 0 {
                        let up = b.cast(p, [0.0, 1.0, 0.0], far).map_or(far, |h| h.0);
                        out.push((top, up, i));
                    }
                }
                y = top - 1e-4;
            }
            out
        }).collect::<Vec<_>>()
    });
    let mut out: Vec<Level> = Vec::new();
    for (z, row) in columns.iter().enumerate() {
        for (x, l) in row.iter().enumerate() {
            for (y, up, i) in l {
                let k = out.iter().position(|v| (v.y - y).abs() < 0.003).unwrap_or_else(|| {
                    out.push(Level { y: *y, room: vec![0.0; n[0] * n[1]], who: vec![u32::MAX; n[0] * n[1]] });
                    out.len() - 1
                });
                (out[k].room[z * n[0] + x], out[k].who[z * n[0] + x]) = (*up, *i);
            }
        }
    }
    out
}

fn hits(w: &World, host: &HashSet<u32>, lo: V3, hi: V3) -> bool {
    let mut bad = false;
    w.near(lo, hi, |i| {
        let p = &w.nodes[i as usize].put;
        bad |= !host.contains(&i) && (0..3).all(|k| p.lo[k] < hi[k] - 1e-4 && p.hi[k] > lo[k] + 1e-4);
    });
    bad
}

pub fn free(core: &Core, w: &World, own: &[u32], a: &Value) -> Result<Value, ApiError> {
    let size: Vec<f32> = crate::args::floats(a, "size");
    let (sw, sh, sd) = (size[0], size[1], size[2]);
    let gap = a["gap"].as_f64().unwrap_or(0.0) as f32;
    let most = a["n"].as_u64().unwrap_or(4) as usize;
    let (lo, hi) = span(w, own);
    let b = crate::feel::scene(core);
    let mine: HashSet<&str> = own.iter().map(|i| w.name(*i as usize)).collect();
    let host: HashSet<u32> = b.names.iter().enumerate().filter(|(_, n)| mine.contains(n.as_str())).map(|(i, _)| i as u32).collect();
    let nodes: HashSet<u32> = own.iter().copied().collect();
    let wide = (hi[0] - lo[0]).max(hi[2] - lo[2]);
    let cell = (sw.min(sd) / 6.0).clamp(wide / 220.0, wide / 12.0).max(1e-4);
    let n = [((hi[0] - lo[0]) / cell).ceil().max(1.0) as usize, ((hi[2] - lo[2]) / cell).ceil().max(1.0) as usize];
    let need = [((sw + 2.0 * gap) / cell).ceil() as usize, ((sd + 2.0 * gap) / cell).ceil() as usize];
    let mut all = Vec::new();
    for mut l in levels(&b, &host, lo, hi, cell, n, sh) {
        let mut open: Vec<bool> = l.room.iter().map(|x| *x >= sh + gap).collect();
        while all.len() < 64 {
            let mut sum = vec![0u32; (n[0] + 1) * (n[1] + 1)];
            for z in 0..n[1] {
                for x in 0..n[0] {
                    sum[(z + 1) * (n[0] + 1) + x + 1] = open[z * n[0] + x] as u32 + sum[z * (n[0] + 1) + x + 1] + sum[(z + 1) * (n[0] + 1) + x] - sum[z * (n[0] + 1) + x];
                }
            }
            let count = |x: usize, z: usize, w: usize, d: usize| sum[(z + d) * (n[0] + 1) + x + w] + sum[z * (n[0] + 1) + x] - sum[z * (n[0] + 1) + x + w] - sum[(z + d) * (n[0] + 1) + x];
            let full = |x: usize, z: usize, w: usize, d: usize| x + w <= n[0] && z + d <= n[1] && count(x, z, w, d) as usize == w * d;
            let mut best: Option<(usize, [usize; 4])> = None;
            for z in 0..n[1].saturating_sub(need[1] - 1) {
                for x in 0..n[0].saturating_sub(need[0] - 1) {
                    if !full(x, z, need[0], need[1]) {
                        continue;
                    }
                    let mut wd = need[0];
                    while full(x, z, wd + 1, need[1]) {
                        wd += 1;
                    }
                    let mut dp = need[1];
                    while full(x, z, wd, dp + 1) {
                        dp += 1;
                    }
                    if best.as_ref().is_none_or(|b| wd * dp > b.0) {
                        best = Some((wd * dp, [x, z, wd, dp]));
                    }
                }
            }
            let Some((area, [x, z, wd, dp])) = best else { break };
            let at = [lo[0] + (x as f32 + wd as f32 * 0.5) * cell, l.y, lo[2] + (z as f32 + dp as f32 * 0.5) * cell];
            let up = (z..z + dp).flat_map(|j| (x..x + wd).map(move |i| (i, j))).map(|(i, j)| l.room[j * n[0] + i]).fold(f32::MAX, f32::min);
            let half = [sw * 0.5 + gap, 0.0, sd * 0.5 + gap];
            let clear = !hits(w, &nodes, [at[0] - half[0], at[1] + 5e-4, at[2] - half[2]], [at[0] + half[0], at[1] + sh, at[2] + half[2]]);
            if clear {
                let who = l.who[(z + dp / 2) * n[0] + x + wd / 2];
                let on = if who == u32::MAX { "" } else { b.names[b.name[who as usize] as usize].as_str() };
                all.push((area, at, [wd as f32 * cell, up, dp as f32 * cell], on.to_string()));
            }
            let (cx, cz) = (x + (wd - need[0]) / 2, z + (dp - need[1]) / 2);
            for j in cz..(cz + need[1]).min(n[1]) {
                for i in cx..(cx + need[0]).min(n[0]) {
                    open[j * n[0] + i] = false;
                }
            }
        }
        l.room.clear();
    }
    all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1[1].total_cmp(&b.1[1])));
    if all.is_empty() {
        return Err(ApiError::not_found(format!("{} has no room for {} × {} × {} m", w.sum(own), r(sw), r(sh), r(sd))).hint("Reduce size or gap, or use another support. scene.list shows its size"));
    }
    Ok(json!(all.into_iter().take(most).map(|(_, p, s, on)| json!({"point": rv(p), "normal": [0, 1, 0], "size": s.map(|x| r(x.min(99.0))), "on": on})).collect::<Vec<_>>()))
}
