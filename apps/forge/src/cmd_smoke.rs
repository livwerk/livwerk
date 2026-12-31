use crate::args;
use crate::digest::{Hash, Sink};
use crate::plume::Plume;
use crate::smoke::{Emit, Grid};
use crate::stage::stage;
use engine_api::{Registry, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::sync::Arc;

pub fn register(reg: &mut Registry) {
    reg.command("sim.smoke", "烟和火(fire、smoke 用的):在一格一格的空气里算", |ctx, a| {
        let path = args::v3s(a, "path", 1)?;
        let (size, secs) = (args::pos(a, "size", 0.4)?, args::f(a, "secs", 4.0).clamp(0.05, 600.0));
        let fire = args::b(a, "fire", true);
        let fine = args::f(a, "fine", 1.0).clamp(0.3, 2.0) * (size / 0.3).clamp(0.55, 1.0);
        let e = Emit { r: if fire { 0.27 } else { 0.3 }, smoke: args::f(a, "smoke", if fire { 0.15 } else { 0.9 }).max(0.0), fire: if fire { args::f(a, "heat", 1.15).max(0.0) } else { 0.12 }, from: args::f(a, "from", 0.0), to: args::f(a, "to", 1e9), seed: args::u(a, "seed", 1) };
        let (lo, hi) = path.iter().fold((path[0], path[0]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        let wind = mul(args::v3(a, "wind", [0.0; 3])?, 1.0 / fm::sqrtf(size));
        let lean = [wind[0].abs(), wind[2].abs()].map(|x| x.min(3.0) * if fire { 0.6 } else { 3.2 });
        let (wide, tall, cell) = if fire { (0.72, 2.5, 1.0 / 34.0 / fine) } else { (1.25, 5.0, 1.0 / 17.0 / fine) };
        let walk = mul(sub(hi, lo), 1.0 / size);
        let base = [-wide - if wind[0] < 0.0 { lean[0] } else { 0.0 }, -0.12, -wide - if wind[2] < 0.0 { lean[1] } else { 0.0 }];
        let span = [wide * 2.0 + lean[0] + walk[0], tall + walk[1], wide * 2.0 + lean[1] + walk[2]];
        let cell = cell.max(fm::cbrtf(span[0] * span[1] * span[2] / 700_000.0));
        let mut g = Grid::new(base, span, cell);
        let k = args::floats(a, "k");
        let knob = |i: usize, d: f32| k.get(i).copied().unwrap_or(d);
        (g.cool, g.lift, g.curl) = (knob(0, 0.9), knob(1, 10.0), knob(2, 0.85));
        let pace = 1.0 / fm::sqrtf(size);
        let fps = 30.0f32;
        let unit = |t: f32| -> V3 {
            let q = (t * fps).clamp(0.0, (path.len() - 1) as f32);
            let i = q as usize;
            let p = lerp(path[i], path[(i + 1).min(path.len() - 1)], q - i as f32);
            mul(sub(p, lo), 1.0 / size)
        };
        let most = 1.0 / 32.0;
        let run = |g: &mut Grid, t: f32, dt: f32| {
            let n = ((dt * pace / most).ceil() as usize).max(1);
            for k in 0..n {
                let now = t + dt * k as f32 / n as f32;
                let v = mul(sub(unit(now + 0.02), unit(now)), 50.0 / pace);
                g.step(dt * pace / n as f32, now * pace, &[(unit(now), v, &Emit { from: e.from * pace, to: e.to * pace, ..e })], wind);
            }
        };
        if e.from <= 0.0 {
            let warm = 2.4 / pace;
            let early = Emit { from: -1e9, ..e };
            let n = (warm * pace / most).ceil() as usize;
            for k in 0..n {
                g.step(most, (k as f32 - n as f32) * most, &[(unit(0.0), [0.0; 3], &early)], wind);
            }
        }
        let frames = (secs * fps).ceil() as usize + 1;
        let mut out = Vec::with_capacity(frames);
        let mut h = Hash::default();
        for f in 0..frames {
            let b = g.pack();
            h.bytes(&b);
            out.push(b);
            if f + 1 < frames {
                run(&mut g, f as f32 / fps, 1.0 / fps);
            }
        }
        let c = args::color(a, "color", if fire { [0.12, 0.11, 0.1, 1.0] } else { [0.72, 0.72, 0.73, 1.0] })?;
        let glow = if fire { args::f(a, "glow", 1.0).max(0.0) } else { 0.0 };
        h.text(&format!("{c:?}{glow}{size}"));
        let bytes: usize = out.iter().map(Vec::len).sum();
        let p = Plume { n: g.n, h: cell * size, lo: add(lo, mul(base, size)), fps, lamp: knob(3, 10.0), reds: [knob(4, 0.08), knob(5, 0.42)], color: [c[0], c[1], c[2]], thick: args::f(a, "thick", 1.0) * 7.0 / size, glow, frames: out };
        stage(ctx).plumes.push(Arc::new(p));
        Ok(json!({"hash": format!("{:032x}", h.end()), "cells": g.n, "frames": frames, "bytes": bytes}))
    }).open().inner();
}
