use crate::digest::{In, Out, Pack, Sink};
use crate::gap::closest;
use crate::script::Core;
use crate::mass::{BODIES, Body};
use crate::solid::{Memo, Put};
use crate::space::World;
use crate::stage::Stage;
use crate::unit;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::noise::Rng;
use std::sync::Arc;

static LEANS: Memo<()> = Memo::new();

fn leant(key: u128, slack: &Value) -> u128 {
    let mut h = crate::digest::Hash::default();
    h.text(&format!("{key:x} {slack}"));
    h.end()
}

fn hash(core: &Core, a: &Value) -> u128 {
    let mut h = crate::digest::Hash::default();
    h.word(core.draft as u32 | (core.bare as u32) << 1);
    h.text(a["desc"].as_str().unwrap_or_default());
    let st = core.ctx.get::<Stage>();
    for o in a["objs"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        h.text(&format!("{:?}", st.objs.digest_of(o)));
    }
    h.end()
}

fn key_of(a: &Value) -> u128 {
    a["key"].as_str().and_then(|k| u128::from_str_radix(k, 16).ok()).unwrap_or(0)
}

pub fn made(a: &Value) -> Option<Arc<engine_core_mesh::Mesh>> {
    crate::drift::FALLEN.get(key_of(a))
}

pub fn xf(v: &Value) -> Xf {
    let c = |v: &Value| [0, 1, 2].map(|k| v[k].as_f64().unwrap_or(0.0) as f32);
    let k = v["s"].as_f64().unwrap_or(1.0) as f32;
    let mut m = [0, 1, 2].map(|i| mul(c(&v["m"][i]), k));
    if v["flip"] == true {
        m[0] = mul(m[0], -1.0);
    }
    Xf { x: m[0], y: m[1], z: m[2], t: c(&v["t"]) }
}

fn v3(v: &Value) -> Result<V3, ApiError> {
    let l: Vec<f32> = v.as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
    if l.len() == 3 { Ok([l[0], l[1], l[2]]) } else { Err(ApiError::bad_args(format!("Expected a point or direction [x, y, z], got {v}"))) }
}

pub fn find(a: &Value) -> Result<Arc<Body>, ApiError> {
    BODIES.get(key_of(a)).ok_or_else(|| ApiError::not_found("This part has no mesh yet"))
}

pub fn moved(b: &Body, x: &Xf) -> Vec<Put> {
    if *x == Xf::ID { b.puts.clone() } else { crate::par::rows(b.puts.len() as u32, &|i| { let p = &b.puts[i as usize]; Put::new(&p.s, x.mul(p.x)) }) }
}

fn sample(b: &Body, a: &Value) -> Vec<(V3, V3, u32)> {
    let mut acc: Vec<(f64, u32, u32)> = Vec::new();
    let mut sum = 0f64;
    for (i, p) in b.puts.iter().enumerate() {
        for (t, q) in p.s.tris.iter().enumerate() {
            sum += (len(cross(sub(q[1], q[0]), sub(q[2], q[0]))) * 0.5 * p.k * p.k) as f64;
            acc.push((sum, i as u32, t as u32));
        }
    }
    if sum <= 0.0 {
        return Vec::new();
    }
    let gap = a["spacing"].as_f64().unwrap_or(0.0) as f32;
    let want = a["count"].as_u64().unwrap_or(if gap > 0.0 { u64::MAX } else { 100 }) as usize;
    let tries = if gap > 0.0 { ((sum / (gap as f64 * gap as f64) * 9.0) as usize).clamp(200, 3_000_000).min(want.saturating_mul(400)) } else { want.saturating_mul(12).max(200) };
    let mut rng = Rng::new(a["seed"].as_u64().unwrap_or(1) ^ 0x51ed);
    let mut grid: std::collections::HashMap<[i32; 3], Vec<V3>> = Default::default();
    let cell = |p: V3| p.map(|x| (x / gap.max(1e-9)).floor() as i32);
    let mut out = Vec::new();
    for _ in 0..tries {
        if out.len() >= want {
            break;
        }
        let x = (rng.f32() as f64 + rng.f32() as f64 / 16_777_216.0) * sum;
        let (_, i, t) = acc[acc.partition_point(|a| a.0 < x).min(acc.len() - 1)];
        let (mut u, mut v) = (rng.f32(), rng.f32());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let p = &b.puts[i as usize];
        let q = p.s.tris[t as usize].map(|q| p.x.point(q));
        let n = norm_or(cross(sub(q[1], q[0]), sub(q[2], q[0])), Y);
        let at = add(q[0], add(mul(sub(q[1], q[0]), u), mul(sub(q[2], q[0]), v)));
        if gap > 0.0 {
            let c = cell(at);
            let near = (-1..=1).any(|x| (-1..=1).any(|y| (-1..=1).any(|z| grid.get(&[c[0] + x, c[1] + y, c[2] + z]).is_some_and(|l| l.iter().any(|o| dist(*o, at) < gap)))));
            if near {
                continue;
            }
        }
        if b.deep(madd(at, n, dist(b.lo, b.hi) * 1e-5), Some(i)) > 0 {
            continue;
        }
        if gap > 0.0 {
            grid.entry(cell(at)).or_default().push(at);
        }
        out.push((at, n, i));
    }
    out
}

fn outside(b: &Body, height: f32, turn: f32, axis: Option<[f32; 2]>, reach: f32) -> Option<(V3, V3, u32)> {
    let c = axis.unwrap_or([(b.lo[0] + b.hi[0]) * 0.5, (b.lo[2] + b.hi[2]) * 0.5]);
    let far = dist(b.lo, b.hi) + 1.0;
    let shoot = |h: f32, a: f32| {
        let d = [engine_core_base::fm::sinf(rad(a)), 0.0, engine_core_base::fm::cosf(rad(a))];
        let o = [c[0] + d[0] * far, b.lo[1] + h, c[1] + d[2] * far];
        b.cast(o, mul(d, -1.0), far).map(|(t, n, i)| (t, madd(o, d, -t), n, i))
    };
    let first = shoot(height, turn);
    if reach > 0.0 {
        let r = first.map_or((b.hi[0] - b.lo[0]).max(b.hi[2] - b.lo[2]) * 0.5, |f| far - f.0).max(reach);
        let da = (reach / r).min(1.0).to_degrees();
        return (0..49).filter(|k| (k % 7 - 3) * (k % 7 - 3) + (k / 7 - 3) * (k / 7 - 3) < 11).filter_map(|k| shoot(height + reach * (k / 7 - 3) as f32 / 3.0, turn + da * (k % 7 - 3) as f32 / 3.0)).chain(first).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, p, n, i)| (p, n, i));
    }
    if let Some((_, p, n, i)) = first {
        return Some((p, n, i));
    }
    let tall = b.hi[1] - b.lo[1];
    [0.002, 0.02, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0].into_iter().find_map(|r: f32| {
        let (dh, da) = (tall * 0.01 * r, 3.0 * r);
        (0..8).filter_map(|k| shoot(height + dh * [1.0, 0.7, 0.0, -0.7, -1.0, -0.7, 0.0, 0.7][k], turn + da * [0.0, 0.7, 1.0, 0.7, 0.0, -0.7, -1.0, -0.7][k])).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, p, n, i)| (p, n, i))
    })
}

fn layers(b: &Body, height: f32, turn: f32, axis: Option<[f32; 2]>) -> Vec<(V3, V3, u32)> {
    let c = axis.unwrap_or([(b.lo[0] + b.hi[0]) * 0.5, (b.lo[2] + b.hi[2]) * 0.5]);
    let far = dist(b.lo, b.hi) + 1.0;
    let turn = turn + 0.0037;
    let d = [engine_core_base::fm::sinf(rad(turn)), 0.0, engine_core_base::fm::cosf(rad(turn))];
    let mut o = [c[0] + d[0] * far, b.lo[1] + height + (b.hi[1] - b.lo[1]) * 1.7e-5, c[1] + d[2] * far];
    let (mut left, mut out) = (far, Vec::new());
    while out.len() < 64 && left > 0.0 {
        let Some((t, n, i)) = b.cast(o, mul(d, -1.0), left) else { break };
        let p = madd(o, d, -t);
        if dot(n, d) > 1e-4 {
            out.push((p, n, i));
        }
        let step = t + far * 1e-5;
        (o, left) = (madd(o, d, -step), left - step);
    }
    out
}

pub fn feel(core: &mut Core, a: &Value) -> Result<Value, ApiError> {
    let op = a["op"].as_str().unwrap_or_default();
    match op {
        "span" => {
            let st = core.ctx.get::<Stage>();
            let l: Vec<&crate::stage::Obj> = st.objs.iter().map(|x| x.1).filter(|o| o.mesh.nt() > 0).collect();
            let (lo, hi) = crate::rays::span(&l);
            return Ok(if l.is_empty() { Value::Null } else { json!([lo, hi]) });
        }
        "scene" => return Ok(json!({"key": format!("{:032x}", scene(core).key)})),
        "has" => {
            let (any, store) = (hash(core, a), core.keep.as_ref());
            let key = if a["slack"].is_null() { any } else { leant(any, &a["slack"]) };
            let leans = LEANS.get(any).is_some() || store.and_then(|k| k.load(k.own(any), "l")).is_some();
            if BODIES.get(key).is_none() && let Some(l) = store.and_then(|k| k.load(k.own(key), "y")).and_then(|b| Pack::get(&mut In(&b))) {
                BODIES.put(key, Arc::new(Body::new(key, l)));
            }
            return Ok(json!({"key": format!("{key:032x}"), "ready": BODIES.get(key).is_some(), "leans": leans}));
        }
        "take" => {
            let mut key = key_of(a);
            if !a["slack"].is_null() {
                LEANS.put(key, ());
                if let Some(k) = &core.keep {
                    k.save(k.own(key), "l", &[]);
                }
                key = leant(key, &a["slack"]);
            }
            let st = core.ctx.get_mut::<Stage>();
            let names: std::collections::BTreeMap<&str, &str> = a["names"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?, p[1].as_str()?))).collect();
            let mut list = Vec::new();
            for id in a["ids"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let Some(o) = (if a["copy"] == true { st.objs.peek(id).cloned() } else { st.objs.remove(id) }) else { continue };
                let spans = st.spans.remove(id).unwrap_or_default();
                let called = unit::labels(id, &spans, o.copies(), &|k| names.get(k).map(|s| s.to_string()));
                list.push((o, (spans, called)));
            }
            if let Some(k) = &core.keep {
                let mut o = Out::default();
                list.put(&mut o);
                k.save(k.own(key), "y", &o.0);
            }
            BODIES.put(key, Arc::new(Body::new(key, list)));
            return Ok(json!({"key": format!("{key:032x}")}));
        }
        "snow" => return snow(core, a),
        "route" => return crate::route::call(core, a),
        "room" => return crate::zone::ask(a),
        "moss" => return moss(core, a),
        "edge" => return crate::curvy::edge(a),
        "seam" => return crate::curvy::seam(a),
        "fill" => return crate::curvy::fill(core, a),
        "sheet" => return crate::curvy::lay(core, a),
        "panel" => return crate::curvy::panel(core, a),
        "dent" => return crate::curvy::dent(core, a),
        "pack" => return crate::stow::pack(core, a),
        "unpack" => return crate::stow::unpack(core, a),
        _ => {}
    }
    let b = find(a)?;
    let x = xf(&a["frame"]);
    let back = x.inverse().ok_or_else(|| ApiError::bad_args("This part is scaled to zero and cannot be queried"))?;
    let k = len(x.x);
    let told = |p: V3, n: V3, d: f32, i: u32| { let (p, n) = (x.point(p), norm_or(x.dir(n), Y)); json!([p[0], p[1], p[2], n[0], n[1], n[2], d, b.name[i as usize]]) };
    let many = |f: &(dyn Fn(&Value) -> Result<Value, ApiError> + Sync)| -> Result<Value, ApiError> {
        let l = a["list"].as_array().cloned().unwrap_or_default();
        let got = if l.len() > 400 { crate::par::rows(l.len().div_ceil(64) as u32, &|r| l[r as usize * 64..((r as usize + 1) * 64).min(l.len())].iter().map(f).collect::<Vec<_>>()).into_iter().flatten().collect::<Result<Vec<_>, _>>()? } else { l.iter().map(f).collect::<Result<Vec<_>, _>>()? };
        Ok(json!({"list": got, "names": b.names}))
    };
    match op {
        "bounds" => {
            let (lo, hi) = if x == Xf::ID { (b.lo, b.hi) } else { let l = moved(&b, &x); l.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (vmin(a, p.lo), vmax(b, p.hi))) };
            Ok(json!([lo, hi]))
        }
        "ray" => many(&|r| {
            let (o, d) = (v3(&r["origin"])?, v3(&r["direction"])?);
            if len(d) < 1e-9 {
                return Err(ApiError::bad_args("raycast direction must not be zero"));
            }
            let d = norm(d);
            Ok(b.cast(back.point(o), norm(back.dir(d)), r["far"].as_f64().map_or(f32::INFINITY, |x| x as f32 / k)).map_or(Value::Null, |(t, n, i)| told(madd(back.point(o), norm(back.dir(d)), t), n, t * k, i)))
        }),
        "near" => many(&|p| { let q = back.point(v3(p)?); Ok(b.nearest(q, f32::INFINITY).map_or(Value::Null, |(d, at, n, i)| told(at, n, d * k, i))) }),
        "inside" => {
            let bad = b.bare();
            many(&|p| {
                let q = back.point(v3(p)?);
                if b.deep(q, None) > 0 {
                    return Ok(json!(true));
                }
                match &bad {
                    Some(w) if (0..3).all(|k| q[k] >= b.lo[k] && q[k] <= b.hi[k]) => Err(ApiError::bad_args(format!("contains needs a closed part: {w}")).hint("Close the opening, or use closestPoint for the distance to the surface")),
                    _ => Ok(json!(false)),
                }
            })
        }
        "surface" => many(&|s| {
            let (h, turn) = (s["height"].as_f64(), s["azimuth"].as_f64().unwrap_or(0.0) as f32);
            let Some(h) = h else { return Err(ApiError::bad_args("Use surface({ height: 1.2, azimuth: 45 }). Height is meters above its lowest point. Azimuth 0 is its front, positive turns toward picture left, in degrees")) };
            let axis = s["axis"].as_array().and_then(|l| Some([l.first()?.as_f64()? as f32, l.get(1)?.as_f64()? as f32]));
            let (out, reach) = (s["offset"].as_f64().unwrap_or(0.0) as f32 / k, s["reach"].as_f64().unwrap_or(0.0) as f32 / k);
            if let Some(hit) = s["hit"].as_str().filter(|h| *h != "outermost") {
                let l = layers(&b, h as f32 / k, turn, axis);
                let one = |(p, n, i): (V3, V3, u32)| told(madd(p, n, out), n, out * k, i);
                return Ok(if hit == "all" { if l.is_empty() { Value::Null } else { json!(l.into_iter().map(one).collect::<Vec<_>>()) } } else { l.last().copied().map_or(Value::Null, one) });
            }
            Ok(outside(&b, h as f32 / k, turn, axis, reach).map_or(Value::Null, |(p, n, i)| told(madd(p, n, out), n, out * k, i)))
        }),
        "sample" => {
            let mut c = a.clone();
            if let Some(g) = a["spacing"].as_f64() {
                c["spacing"] = json!(g / k as f64);
            }
            Ok(json!({"list": sample(&b, &c).into_iter().map(|(p, n, i)| told(p, n, 0.0, i)).collect::<Vec<_>>(), "names": b.names}))
        }
        "volume" => match b.bare() {
            Some(w) => Err(ApiError::bad_args(format!("volume needs a closed part: {w}")).hint("Close the opening first")),
            None => Ok(json!(b.volume() * (k as f64).powi(3))),
        },
        "section" => {
            let l = moved(&b, &x);
            let (lo, hi) = l.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (vmin(a, p.lo), vmax(b, p.hi)));
            let (u, at) = crate::slice::axis(a, lo, hi)?;
            let (mut loops, mut area) = (Vec::new(), 0f32);
            for p in &l {
                for c in crate::slice::cut(p, u, at) {
                    area += if c.shut { crate::slice::area(&c.pts) } else { 0.0 };
                    loops.push(crate::slice::thin(&c.pts, dist(lo, hi) * 2e-4));
                }
            }
            let (a, z) = loops.iter().flatten().fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), p| ([a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])]));
            Ok(json!({"loops": loops, "area": area.abs(), "size": if loops.is_empty() { [0.0; 2] } else { [z[0] - a[0], z[1] - a[1]] }}))
        }
        "gap" | "overlap" => {
            let c = find(&a["other"])?;
            let y = xf(&a["other"]["frame"]);
            let (p, q) = (moved(&b, &x), moved(&c, &y));
            if op == "overlap" {
                let hit = crate::par::rows(p.len() as u32, &|i| q.iter().filter(|o| !p[i as usize].apart(o, 0.0)).any(|o| crate::touch::meet(&p[i as usize], o, 0.0).is_some_and(|m| m.deep > 1e-4 || !(p[i as usize].s.closed && o.s.closed) && crate::gap::gap(&p[i as usize], o, 1e-6).is_some())));
                return Ok(json!(hit.contains(&true)));
            }
            Ok(closest(&p.iter().collect::<Vec<_>>(), &q.iter().collect::<Vec<_>>(), f32::MAX).map_or(Value::Null, |n| json!({"distance": n.d, "from": n.a, "to": n.b, "names": [b.names[b.name[n.i as usize] as usize], c.names[c.name[n.j as usize] as usize]]})))
        }
        _ => Err(ApiError::not_found(format!("Unknown query {op}"))),
    }
}

pub fn scene(core: &Core) -> Arc<Body> {
    let w = World::of(core.ctx.get::<Stage>());
    BODIES.of(w.key ^ 0x5CE7E, || {
        let st = core.ctx.get::<Stage>();
        let list = st.objs.iter().map(|(id, o)| {
            let spans = st.spans.get(id).cloned().unwrap_or_default();
            let called = unit::labels(id, &spans, o.copies(), &|k| st.names.get(k).cloned());
            (o.clone(), (spans, called))
        }).collect();
        Arc::new(Body::new(w.key ^ 0x5CE7E, list))
    })
}

fn snow(core: &Core, a: &Value) -> Result<Value, ApiError> {
    let f = |n: &str, d: f32| a[n].as_f64().map_or(d, |x| x as f32);
    let lot = |k: &str| a[k].as_array().into_iter().flatten().map(|o| Ok((find(o)?, xf(&o["frame"])))).collect::<Result<Vec<_>, ApiError>>();
    let (on, near, press) = (lot("on")?, lot("against")?, lot("press")?);
    let wide = on.iter().map(|(b, x)| dist(b.lo, b.hi) * len(x.x)).fold(0.0, f32::max);
    let depth = f("depth", 0.12).max(1e-4);
    let w = crate::drift::Want { depth, cell: f("cell", (depth * 0.3).max(wide / 900.0)).max(depth * 0.05), bank: f("bank", 0.6), lip: f("lip", depth * 0.32), lumps: f("lumps", 0.35), steep: engine_core_base::fm::cosf(rad(f("steep", 64.0))), least: f("least", depth * depth * 0.3), cover: f("cover", 1.0), patch: f("patch", 1.2), melt: f("melt", 0.0), seed: f("seed", 1.0) as i32 };
    let told = format!("{}{}{}{}", a["on"], a["against"], a["press"], json!([w.depth, w.cell, w.bank, w.lip, w.lumps, w.steep, w.least, w.cover, w.patch, w.melt, w.seed]));
    kept(core, &told, || Ok(crate::drift::lay(&on, &near, &press, &w)))
}

fn moss(core: &Core, a: &Value) -> Result<Value, ApiError> {
    let f = |n: &str, d: f32| a[n].as_f64().map_or(d, |x| x as f32);
    let on = a["on"].as_array().into_iter().flatten().map(|o| Ok((find(o)?, xf(&o["frame"])))).collect::<Result<Vec<_>, ApiError>>()?;
    let w = crate::moss::Want { depth: f("depth", 0.015).max(1e-4), cover: f("cover", 0.45), patch: f("patch", 0.25).max(1e-3), steep: engine_core_base::fm::cosf(rad(f("steep", 75.0))), seed: f("seed", 1.0) as u32, cell: f("cell", 0.0) };
    kept(core, &format!("苔{}{}", a["on"], json!([w.depth, w.cover, w.patch, w.steep, w.seed, w.cell])), || Ok(crate::moss::lay(&on, &w)))
}

pub fn kept(core: &Core, told: &str, make: impl FnOnce() -> Result<engine_core_mesh::Mesh, ApiError>) -> Result<Value, ApiError> {
    let mut h = crate::digest::Hash::default();
    crate::digest::Sink::text(&mut h, told);
    let key = h.end();
    let kept = core.keep.as_ref().map(|k| (k, k.own(key)));
    let m = match crate::drift::FALLEN.get(key) {
        Some(m) => m,
        None => {
            let m = match kept.and_then(|(k, h)| k.load(h, "v")).and_then(|b| crate::drift::read(&b)) {
                Some(m) => m,
                None => {
                    let m = make()?;
                    if let Some((k, h)) = kept {
                        k.save(h, "v", &crate::drift::write(&m));
                    }
                    m
                }
            };
            let m = Arc::new(m);
            crate::drift::FALLEN.put(key, m.clone());
            m
        }
    };
    if m.nt() == 0 {
        return Ok(Value::Null);
    }
    let (lo, hi) = m.bounds();
    Ok(json!({"key": format!("{key:032x}"), "box": [lo, hi], "tris": m.nt()}))
}
