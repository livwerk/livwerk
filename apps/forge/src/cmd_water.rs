use crate::args;
use crate::digest::{Hash, In, Out, Pack, Sink};
use crate::flex::{Flex, Path};
use crate::motion::{Keys, Motion};
use crate::pool::{Pool, Snap, lanes};
use crate::reel_cast::Cast;
use crate::spray::{Drop, Spray};
use crate::splash::{Body, Splash};
use crate::stage::{Obj, Stage, stage};
use crate::swe::Flow;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::topo;
use engine_core_mesh::v::*;
use std::collections::BTreeSet;
use std::sync::Arc;

const PACE: f32 = 60.0;
const FPS: f32 = 30.0;
const MOST: usize = 5200;

fn swim(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let ids = args::strs(a, "ids");
    let mut all = Vec::new();
    for id in &ids {
        let o = st.obj(id)?;
        all.push(o.mesh.pos.iter().map(|p| o.xf.point(*p)).collect::<Vec<V3>>());
    }
    let (lo, hi) = all.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let (mid, size) = (mul(add(lo, hi), 0.5), sub(hi, lo));
    let head = args::v3(a, "head", Z)?;
    let k = (0..3).max_by(|x, y| size[*x].total_cmp(&size[*y])).unwrap_or(0);
    let mut long = [0.0; 3];
    long[k] = if head[k] < 0.0 { -1.0 } else { 1.0 };
    let up = if k == 1 { if head[2].abs() > 0.5 { Z } else { X } } else { Y };
    let half = (size[k] * 0.5).max(1e-3);
    let path = Arc::new(Path::new(args::f(a, "fps", 60.0), args::v3s(a, "path", 2)?, args::floats(a, "roll"), args::floats(a, "aim").chunks_exact(2).map(|x| [x[0], x[1]]).collect(), head));
    if path.roll.len() != path.p.len() {
        return Err(args::bad("roll", "must be as long as path", &Value::Null));
    }
    for (id, rest) in ids.iter().zip(all) {
        let f = Flex { rest, mid, ax: [long, up, cross(up, long)], half, path: path.clone(), wave: args::f(a, "wave", 0.03), beat: args::f(a, "beat", 1.6), coil: args::f(a, "coil", half * 2.6).max(0.02) };
        st.motions.insert(id.clone(), Arc::new(Motion { fps: 60.0, keys: Keys::Flex(f) }));
        let own = match &st.motions[id].keys {
            Keys::Flex(f) => f.rest.clone(),
            _ => Vec::new(),
        };
        let o = st.obj_mut(id)?;
        let xf = std::mem::replace(&mut o.xf, engine_core_mesh::Xf::ID);
        o.mesh.nrm.iter_mut().for_each(|n| *n = xf.normal(*n));
        o.mesh.pos = own;
    }
    Ok(json!({"ids": ids}))
}

fn solid(tris: &[[V3; 3]]) -> Vec<[V3; 3]> {
    const LEAF: f32 = 0.05;
    let (w, idx) = (topo::weld(tris.as_flattened(), 1e-5), (0..tris.len() as u32 * 3).collect::<Vec<u32>>());
    let (own, n) = topo::components(&idx, &w.class, w.n);
    let mut area = vec![0f32; n];
    tris.iter().zip(&own).for_each(|(t, k)| area[*k as usize] += len(cross(sub(t[1], t[0]), sub(t[2], t[0]))) * 0.5);
    tris.iter().zip(&own).filter(|(_, k)| area[**k as usize] > LEAF).map(|(t, _)| *t).collect()
}

fn bed(c: &Cast, skip: &BTreeSet<usize>, n: [usize; 2], cell: f32, lo: [f32; 2], level: f32, depth: f32) -> Vec<f32> {
    let s = &c.sc.soup;
    let mat = |t: usize| &c.sc.sc.mats[s.mat[t] as usize];
    let near = |t: &usize| s.pos[*t].iter().any(|p| p[1] > level - depth);
    let all: Vec<usize> = (0..s.pos.len()).filter(|t| near(t) && !skip.contains(&(s.obj[*t] as usize)) && !matches!(mat(*t).alpha, engine_core_trace::Alpha::Mask(_) | engine_core_trace::Alpha::Blend)).collect();
    let (thin, thick): (Vec<usize>, Vec<usize>) = all.into_iter().partition(|t| mat(*t).two_sided);
    let at = |l: Vec<usize>| l.into_iter().map(|t| s.pos[t]).collect::<Vec<[V3; 3]>>();
    let mut keep = at(thick);
    keep.extend(solid(&at(thin)));
    let bvh = crate::ray::Bvh::build(&keep);
    crate::par::rows(n[1] as u32, &|j| (0..n[0]).map(|i| {
        let o = [lo[0] + cell * i as f32, level + 0.4, lo[1] + cell * j as f32];
        let buried = bvh.hit(o, Y, 0.0, 30.0).is_some_and(|h| { let t = keep[h.tri as usize]; cross(sub(t[1], t[0]), sub(t[2], t[0]))[1] > 0.0 });
        if buried {
            return 0.4;
        }
        bvh.hit(o, [0.0, -1.0, 0.0], 0.0, depth + 0.4).map_or(-depth, |h| 0.4 - h.t).clamp(-depth, 0.4)
    }).collect::<Vec<f32>>()).concat()
}

type Solved = (Vec<Snap>, Vec<Drop>, f32);

fn freeze(x: &Solved) -> Vec<u8> {
    let mut o = Out::default();
    x.2.put(&mut o);
    o.word(x.0.len() as u32);
    x.0.iter().for_each(|s| s.put(&mut o));
    o.word(x.1.len() as u32);
    x.1.iter().for_each(|d| [d.from, d.to, d.p[0], d.p[1], d.p[2], d.v[0], d.v[1], d.v[2], d.r, d.thread].iter().for_each(|v| v.put(&mut o)));
    o.0
}

fn thaw(b: &[u8]) -> Option<Solved> {
    let mut r = In(b);
    let (speed, n) = (f32::get(&mut r)?, r.word()?);
    let frames = (0..n).map(|_| Snap::get(&mut r)).collect::<Option<Vec<_>>>()?;
    let n = r.word()?;
    let drops = (0..n).map(|_| {
        let mut f = || f32::get(&mut r);
        Some(Drop { from: f()?, to: f()?, p: [f()?, f()?, f()?], v: [f()?, f()?, f()?], r: f()?, thread: f()? })
    }).collect::<Option<Vec<_>>>()?;
    Some((frames, drops, speed))
}

fn solve(mut f: Flow, cast: &Cast, bodies: &[Body], a: &Value, total: usize, level: f32, seed: u32) -> Result<Solved, ApiError> {
    let run = |f: &mut Flow, span: f32, dots: &[crate::swe::Dot]| {
        let k = (span / f.substep()).ceil().max(1.0);
        let every = (k as usize).div_ceil(3);
        for i in 0..k as usize {
            f.kick = if i == 0 { span } else { 0.0 };
            f.step(span / k, if i % every == 0 { span / k * every.min(k as usize - i) as f32 } else { 0.0 }, dots);
        }
    };
    (0..(args::f(a, "warm", 6.0) * PACE) as usize).for_each(|_| run(&mut f, 1.0 / PACE, &[]));
    f.time = 0.0;
    let every = (PACE / FPS) as usize;
    let mut frames = Vec::with_capacity(total / every + 1);
    let mut sp = Splash::new(args::f(a, "spray", 1.0).clamp(0.0, 8.0), level, seed);
    for k in 0..total {
        if k % every == 0 {
            frames.push(Snap::of(&f));
        }
        let dots = sp.frame(cast, bodies, &mut f, k as f32 / PACE, 1.0 / PACE);
        run(&mut f, 1.0 / PACE, &dots);
    }
    if let Some(p) = a["peek"].as_str() {
        peek(&f, p)?;
    }
    let speed = f.speed();
    Ok((frames, sp.drops, speed))
}

fn peek(f: &Flow, p: &str) -> Result<(), ApiError> {
    let (w, h) = (f.n[0] as u32, f.n[1] as u32);
    let mut t = crate::stage::Tex::new(w * 3, h, true);
    let g = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    for (c, x) in f.h.iter().enumerate() {
        let (i, j) = (c as u32 % w, c as u32 / w);
        let (e, m) = (g((x + f.bed[c]) * 2.5 + 0.5), g(f.foam[c]));
        t.put(i, j, if *x < 0.01 { [90, 60, 30, 255] } else { [e, e, e, 255] });
        t.put(i + w, j, [m, m, m, 255]);
        let s = (f.u[j as usize * (f.n[0] + 1) + i as usize].powi(2) + f.w[c].powi(2)).sqrt();
        t.put(i + 2 * w, j, [g(s / 3.0), g(s / 3.0 - 0.3), 40, 255]);
    }
    crate::cmd_io::save_png(std::path::Path::new(p), &t).map(drop)
}

fn water(st: &Stage, a: &Value) -> Result<(Pool, Spray, Value), ApiError> {
    let id = args::s(a, "id", "").to_string();
    let (at, size) = (args::v3(a, "at", [0.0; 3])?, args::floats(a, "size"));
    let (wide, long) = (size.first().copied().unwrap_or(6.0).max(0.2), size.get(1).copied().unwrap_or(6.0).max(0.2));
    let (secs, depth) = (args::f(a, "secs", 4.0).clamp(0.1, 600.0), args::f(a, "depth", 0.8).clamp(0.02, 20.0));
    let cell = args::f(a, "cell", 0.0).max((wide * long / 120_000.0).sqrt()).max(0.01);
    let n = [((wide / cell) as usize + 1).max(8), ((long / cell) as usize + 1).max(8)];
    let lo = [at[0] - cell * (n[0] - 1) as f32 * 0.5, at[2] - cell * (n[1] - 1) as f32 * 0.5];
    let goal = args::floats(a, "flow");
    let goal = [goal.first().copied().unwrap_or(0.0), goal.get(1).copied().unwrap_or(0.0)];
    let (rough, fizz, seed) = (args::f(a, "rough", 0.4).clamp(0.0, 3.0), args::f(a, "foam", 0.6).clamp(0.0, 4.0), args::u(a, "seed", 1));
    let cast = Cast::new(st, a)?;
    let movers = args::strs(a, "bodies");
    let mut skip: BTreeSet<usize> = cast.ids.iter().enumerate().filter(|(_, k)| movers.contains(k) || **k == id || st.pools.contains_key(*k) || st.sprays.contains_key(*k)).map(|x| x.0).collect();
    skip.extend((0..cast.ids.len()).filter(|i| cast.physical(*i)));
    let bed = bed(&cast, &skip, n, cell, lo, at[1], depth);
    let bodies: Vec<Body> = cast.ids.iter().enumerate().filter(|(_, k)| movers.contains(k)).map(|(i, _)| Body::new(&cast, i, seed)).collect();
    let total = (secs * PACE).ceil() as usize + 2;
    let key = {
        let mut h = Hash::default();
        [include_str!("swe.rs"), include_str!("splash.rs"), include_str!("pool.rs"), include_str!("spray.rs"), include_str!("../../forge-mesh/src/flex.rs")].iter().for_each(|s| h.text(s));
        ["flow", "rough", "foam", "seed", "warm", "spray", "secs", "wake", "brim", "lift", "edge"].iter().for_each(|k| h.text(&a[*k].to_string()));
        [n[0], n[1]].iter().for_each(|x| h.word(*x as u32));
        [cell, lo[0], lo[1], at[1]].iter().chain(&bed).for_each(|x| h.word(x.to_bits()));
        (0..total).step_by(4).for_each(|k| bodies.iter().for_each(|b| b.trace(&cast, k as f32 / PACE).as_flattened().iter().for_each(|x| h.word(x.to_bits()))));
        h.end()
    };
    let mut store = crate::keep::dir_default().and_then(crate::keep::Keep::open);
    let old = store.as_mut().and_then(|k| k.load(key, "w")).and_then(|b| thaw(&b));
    let (frames, drops, speed) = match old {
        Some(x) => x,
        None => {
            let mut f = Flow::new(n, cell, lo, bed, goal, rough, fizz, seed);
            f.wake = args::f(a, "wake", 1.0).clamp(0.0, 4.0);
            f.brim = args::f(a, "brim", 1.0).clamp(0.0, 8.0);
            f.edge = args::f(a, "edge", 20.0).clamp(1.0, 40.0);
            f.lift = args::f(a, "lift", 0.7).clamp(0.0, 1.0);
            let x = solve(f, &cast, &bodies, a, total, at[1], seed)?;
            if let Some(k) = &store {
                k.save(key, "w", &freeze(&x));
            }
            x
        }
    };
    let c = args::color(a, "color", [0.006, 0.085, 0.082, 1.0])?;
    let clear = args::f(a, "clear", 1.6).max(0.02);
    let hue = [c[0], c[1], c[2]].map(|x| x.max(1e-4));
    let most = hue[0].max(hue[1]).max(hue[2]);
    let absorb = args::v3(a, "absorb", hue.map(|x| (0.45 + 1.5 * (1.0 - x / most)) / clear))?;
    let scatter = args::v3(a, "scatter", [0, 1, 2].map(|i| absorb[i] * hue[i].min(0.9)))?;
    let white = args::f(a, "white", 0.0).clamp(0.0, 1.5);
    let fine = if args::b(a, "fine", true) { [600usize, 400] } else { [260, 180] };
    let look = engine_core_trace::mat::Pool { scatter, foam: if fizz > 0.0 { 1.0 } else { 0.0 }, ripple: args::f(a, "ripple", 1.0), level: at[1], reach: 0.6, port: args::f(a, "port", 0.05).max(0.0), way: if goal[0].abs() + goal[1].abs() > 0.05 { engine_core_base::fm::atan2f(goal[0], goal[1]) } else { 10.0 }, white, strand: args::f(a, "strand", 0.36).clamp(0.1, 1.0), thread: args::f(a, "thread", 1.0).clamp(0.0, 2.0), veil: args::f(a, "veil", 0.35).clamp(0.0, 1.0), crumb: args::f(a, "crumb", 0.0).clamp(0.0, 1.0), gloom: args::f(a, "gloom", 2.0).clamp(0.0, 10.0), rim: args::f(a, "rim", 0.0).clamp(0.0, 30.0), span: 1.0 };
    let pool = Pool { n, cell, lo, level: at[1], fps: FPS, chop: args::f(a, "chop", rough * 1.2), swell: { let s = args::floats(a, "swell"); [s.first().copied().unwrap_or(0.0).clamp(0.0, 0.5), s.get(1).copied().unwrap_or(0.6).max(0.05), s.get(2).copied().unwrap_or(1.0)] }, seed, grid: fine, look, absorb, lanes: lanes(&frames, n, cell, (goal[0] * goal[0] + goal[1] * goal[1]).sqrt()), frames };
    let many = (0..(secs * 20.0) as usize + 1).map(|k| { let t = k as f32 / 20.0; drops.iter().filter(|d| d.from <= t && t < d.to).count() }).max().unwrap_or(0).clamp(8, MOST);
    let peak = pool.frames.iter().map(|s| s.peak()).fold(0f32, f32::max);
    let info = json!({"cells": n, "cell": cell, "drops": drops.len(), "at_once": many, "peak": peak, "speed": speed});
    Ok((pool, Spray::new(drops, [many / 6, many - many / 6]), info))
}

pub fn register(reg: &mut Registry) {
    reg.command("sim.swim", "沿着轨迹弯着身子走(go 的 swim 用的)", |ctx, a| swim(stage(ctx), a)).open().inner();
    reg.command("sim.water", "流动的水:绕着石头流、起浪、起泡,东西进出水有水花(water 用的)", |ctx, a| {
        let (pool, spray, mut info) = water(ctx.get::<Stage>(), a)?;
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let mat = args::s(a, "mat", "river water").to_string();
        let mut h = Hash::default();
        h.text(&a.to_string());
        pool.frames.iter().for_each(|f| h.bytes(&f.bytes()));
        spray.drops.iter().flat_map(|d: &Drop| [d.from, d.to, d.r, d.p[0], d.p[1], d.p[2]]).for_each(|x| h.word(x.to_bits()));
        let floor = [pool.lo[0], pool.level - 30.0, pool.lo[1]];
        let own = format!("{id}~spray");
        let mut m = engine_core_mesh::Mesh::new();
        let k = m.mat(&format!("{mat} drops"));
        for _ in 0..spray.tris() {
            let b = m.pos.len() as u32;
            (0..3).for_each(|_| { m.push(floor, Y, [0.0; 2], [255; 4]); });
            m.idx.extend([b, b + 1, b + 2]);
            m.tri_mat.push(k);
        }
        st.objs.insert(id.clone(), Obj::new(pool.mesh(&mat)));
        st.objs.insert(own.clone(), Obj::new(m));
        st.pools.insert(id, Arc::new(pool));
        st.sprays.insert(own.clone(), Arc::new(spray));
        (info["hash"], info["spray"]) = (json!(format!("{:032x}", h.end())), json!(own));
        Ok(info)
    }).open().inner();
}
