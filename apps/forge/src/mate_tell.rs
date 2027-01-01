use crate::mate::{Body, End, Gear, Kind, P3, Rule, What, World, app, cross, dot, norm, v3};
use crate::mate_solve::{Job, NEAR};
use engine_api::{ApiError, Value, json};
use engine_core_base::fm;

const DEG: f64 = std::f64::consts::PI / 180.0;

struct Free {
    n: usize,
    pairs: Vec<usize>,
    own: Vec<Vec<P3>>,
    each: Vec<Vec<(P3, P3)>>,
}

fn eigen(mut a: Vec<f64>, n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut v = vec![0.0; n * n];
    (0..n).for_each(|i| v[i * n + i] = 1.0);
    for _ in 0..40 {
        let off: f64 = (0..n).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| a[i * n + j] * a[i * n + j]).sum();
        if off < 1e-24 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p * n + q].abs() < 1e-18 {
                    continue;
                }
                let t = (a[q * n + q] - a[p * n + p]) / (2.0 * a[p * n + q]);
                let t = (if t >= 0.0 { 1.0 } else { -1.0 }) / (t.abs() + (t * t + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (x, y) = (a[k * n + p], a[k * n + q]);
                    (a[k * n + p], a[k * n + q]) = (c * x - s * y, s * x + c * y);
                }
                for k in 0..n {
                    let (x, y) = (a[p * n + k], a[q * n + k]);
                    (a[p * n + k], a[q * n + k]) = (c * x - s * y, s * x + c * y);
                    let (x, y) = (v[k * n + p], v[k * n + q]);
                    (v[k * n + p], v[k * n + q]) = (c * x - s * y, s * x + c * y);
                }
            }
        }
    }
    ((0..n).map(|i| a[i * n + i]).collect(), v)
}

fn freedom(w: &World, job: &Job, locked: bool) -> Free {
    let n = w.bodies.len();
    let moving: Vec<usize> = (0..n).filter(|b| !w.bodies[*b].still).collect();
    let at = |b: usize| moving.iter().position(|x| *x == b).map(|x| x * 6);
    let dim = moving.len() * 6;
    let mut rows = Vec::new();
    for r in &job.rules {
        let mut one = r.clone();
        if locked && matches!(r.what, What::Hinge | What::Rail) {
            one.value = Some(w.value(r));
        }
        w.rows(&one, locked && one.value.is_some(), &mut rows);
    }
    rows.extend(job.gears.iter().map(|g| w.geared(g, &job.rules)));
    let mut base: Vec<Vec<f64>> = Vec::new();
    for r in &rows {
        let mut v = vec![0.0; dim];
        for (b, g) in &r.g {
            if let Some(o) = at(*b) {
                (0..6).for_each(|k| v[o + k] += g[k]);
            }
        }
        let first = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        for _ in 0..2 {
            for q in &base {
                let d: f64 = q.iter().zip(&v).map(|(a, b)| a * b).sum();
                v.iter_mut().zip(q).for_each(|(x, y)| *x -= y * d);
            }
        }
        let l = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        if l > first * 1e-5 && l > 1e-8 {
            v.iter_mut().for_each(|x| *x /= l);
            base.push(v);
        }
    }
    let block = |i: usize, j: usize| -> [[f64; 6]; 6] {
        std::array::from_fn(|x| std::array::from_fn(|y| (if i * 6 + x == j * 6 + y { 1.0 } else { 0.0 }) - base.iter().map(|q| q[i * 6 + x] * q[j * 6 + y]).sum::<f64>()))
    };
    let lift = |i: usize| -> [[f64; 6]; 6] {
        let o = w.bodies[moving[i]].t;
        std::array::from_fn(|x| std::array::from_fn(|y| match (x < 3, y < 3) {
            (true, true) | (false, false) => (x == y) as u8 as f64 * if x < 3 { 1.0 } else { 1.0 / w.size },
            (true, false) => { let mut e = [0.0; 3]; e[y - 3] = 1.0 / w.size; -cross(e, o)[x] }
            _ => 0.0,
        }))
    };
    let mut own = vec![Vec::new(); n];
    let mut each = vec![Vec::new(); n];
    for (i, b) in moving.iter().enumerate() {
        let a = block(i, i);
        let (e, v) = eigen(a.iter().flatten().copied().collect(), 6);
        let l = lift(i);
        for k in (0..6).filter(|k| e[*k] > 1e-6) {
            let t: [f64; 6] = std::array::from_fn(|x| (0..6).map(|y| l[x][y] * v[y * 6 + k]).sum());
            each[*b].push(([t[0], t[1], t[2]], [t[3], t[4], t[5]]));
        }
        own[*b] = each[*b].iter().map(|x| x.1).collect();
    }
    let pairs = job.rules.iter().map(|r| {
        let ends: Vec<(usize, f64)> = [(r.a.body, 1.0), (r.b.body, -1.0)].into_iter().filter_map(|(b, s)| moving.iter().position(|x| *x == b).map(|i| (i, s))).collect();
        let l: Vec<[[f64; 6]; 6]> = ends.iter().map(|e| lift(e.0)).collect();
        let scale = |x: usize| if x < 3 { 1.0 } else { w.size };
        let mut a = vec![0.0; 36];
        for x in 0..6 {
            for y in 0..6 {
                a[x * 6 + y] = l.iter().map(|m| (0..6).map(|k| m[x][k] * m[y][k]).sum::<f64>()).sum::<f64>() * scale(x) * scale(y);
            }
        }
        for q in &base {
            let v: [f64; 6] = std::array::from_fn(|x| ends.iter().zip(&l).map(|((i, s), m)| (0..6).map(|k| m[x][k] * q[i * 6 + k]).sum::<f64>() * s).sum::<f64>() * scale(x));
            (0..36).for_each(|k| a[k] -= v[k / 6] * v[k % 6]);
        }
        eigen(a, 6).0.into_iter().filter(|e| *e > 1e-6).count()
    }).collect();
    Free { n: dim - base.len(), pairs, own, each }
}

fn motion(l: &[(P3, P3)], spins: &[P3], size: f64) -> Value {
    let len = |a: P3| dot(a, a).sqrt();
    if l.len() == 1 {
        let (v, o) = l[0];
        if len(o) * size > len(v) * 1e-4 {
            let axis = norm(o);
            let at = cross(o, v).map(|x| x / dot(o, o));
            return json!({"turn": axis, "at": at});
        }
        return json!({"slide": norm(v)});
    }
    let mut span: Vec<P3> = Vec::new();
    for s in spins {
        let mut v = *s;
        for q in &span {
            let d = dot(v, *q);
            v = [0, 1, 2].map(|k| v[k] - q[k] * d);
        }
        if len(v) * size > 1e-4 {
            span.push(norm(v));
        }
    }
    json!({"turns": span.len(), "slides": l.len() - span.len(), "axis": if span.len() == 1 { json!(span[0]) } else { Value::Null }})
}

fn gauge(w: &World, r: &Rule) -> Value {
    let see = |e: &End, v: P3, point: bool| w.bodies.get(e.body).map_or(v, |b| { let q = app(&b.m, v); if point { [0, 1, 2].map(|k| q[k] + b.t[k]) } else { q } });
    let (pa, pb, da, db) = (see(&r.a, r.a.p, true), see(&r.b, r.b.p, true), see(&r.a, r.a.d, false), see(&r.b, r.b.d, false));
    let off = [0, 1, 2].map(|k| pa[k] - pb[k]);
    let len = |a: P3| dot(a, a).sqrt();
    let lean = fm::atan2(len(cross(da, db)), dot(da, db)) / DEG;
    let line = lean.min(180.0 - lean);
    let side = len(cross(off, db));
    let far = |v: f64| json!({"far": v});
    let turn = |v: f64| json!({"turn": v});
    let pick = |a: f64, m: f64, all: Value| if a > 1e-4 { turn(a) } else if m.abs() > NEAR { far(m) } else { all };
    match r.what {
        What::Mate => pick(180.0 - lean, dot(off, db) - r.gap, Value::Null),
        What::Align if r.a.kind == Kind::Face => pick(lean, dot(off, db) - r.gap, Value::Null),
        What::Align | What::Coaxial => pick(line, side, Value::Null),
        What::Hinge => pick(line, if side > NEAR { side } else { dot(off, db) - r.gap }, turn(crate::mate::wrap(w.value(r) - r.value.unwrap_or(w.value(r))) / DEG)),
        What::Rail => pick(lean, side, far(w.value(r) - r.value.unwrap_or(w.value(r)))),
        What::Pin => far(len(off)),
        What::Angle => json!({"turn": lean - r.value.unwrap_or(0.0) / DEG, "is": lean}),
        _ => {
            let mut rows = Vec::new();
            let mut one = r.clone();
            (one.range, one.spin) = (None, None);
            w.rows(&one, false, &mut rows);
            let miss = rows.last().map_or(0.0, |x| x.r);
            if line > 1e-4 && r.a.kind == r.b.kind { turn(line) } else { json!({"far": miss, "is": r.value.map(|v| v + miss)}) }
        }
    }
}

fn core(job: &Job, from: &World) -> Vec<(usize, Value)> {
    let n = job.rules.len();
    let bad = |on: &[bool]| job.solve(from, on).1 > NEAR * NEAR;
    let first = |k: usize| (0..n).map(|i| i < k).collect::<Vec<_>>();
    let (mut lo, mut hi) = (0, n);
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if bad(&first(mid)) { hi = mid } else { lo = mid }
    }
    let mut on = first(hi);
    for i in (0..hi.saturating_sub(1)).rev() {
        on[i] = false;
        if !bad(&on) {
            on[i] = true;
        }
    }
    (0..n).filter(|i| on[*i]).map(|i| {
        let mut rest = on.clone();
        rest[i] = false;
        (i, gauge(&job.solve(from, &rest).0, &job.rules[i]))
    }).collect()
}

fn read(a: &Value) -> Result<(World, Job), ApiError> {
    let n = a["bodies"].as_array().map_or(0, Vec::len);
    let bodies = a["bodies"].as_array().into_iter().flatten().map(|b| Body { m: [0, 1, 2].map(|k| v3(&b["m"][k])), t: v3(&b["t"]), still: b["still"] == true }).collect();
    let end = |e: &Value| End {
        body: e["body"].as_u64().map_or(usize::MAX, |x| (x as usize).min(n)),
        kind: match e["kind"].as_str() { Some("face") => Kind::Face, Some("line") => Kind::Line, _ => Kind::Point },
        p: v3(&e["p"]), d: norm(v3(&e["d"])), x: norm(v3(&e["x"])), r: e["r"].as_f64().unwrap_or(0.0),
    };
    let mut rules = Vec::new();
    for r in a["rules"].as_array().into_iter().flatten() {
        let what = match r["what"].as_str().unwrap_or_default() {
            "mate" => What::Mate, "align" => What::Align, "coaxial" => What::Coaxial, "distance" => What::Distance, "angle" => What::Angle, "tangent" => What::Tangent,
            "on" => What::On, "pin" => What::Pin, "hinge" => What::Hinge, "rail" => What::Rail,
            x => return Err(ApiError::not_found(format!("Unknown relation {x}"))),
        };
        let k = if matches!(what, What::Hinge | What::Angle) { DEG } else { 1.0 };
        rules.push(Rule { what, a: end(&r["a"]), b: end(&r["b"]), gap: r["gap"].as_f64().unwrap_or(0.0), value: r["value"].as_f64().map(|x| x * k), range: r["range"][0].as_f64().zip(r["range"][1].as_f64()).map(|(x, y)| [x * k, y * k]), spin: r["spin"].as_f64().map(|x| x * DEG), inside: r["inside"] == true, sense: r["sense"].as_f64().filter(|_| matches!(what, What::Hinge | What::Coaxial | What::Align)).unwrap_or(0.0) });
    }
    let m = rules.len();
    let unit = |i: usize| if rules[i].what == What::Rail { 1.0 } else { DEG };
    let gears = a["gears"].as_array().into_iter().flatten().filter_map(|g| {
        let (x, y) = (g["a"].as_u64()? as usize, g["b"].as_u64()? as usize);
        (x < m && y < m).then(|| Gear { a: x, b: y, ratio: g["ratio"].as_f64().unwrap_or(1.0) * unit(y) / unit(x), base: g["base"].as_f64().unwrap_or(0.0) * unit(y) })
    }).collect();
    let pull = a["pull"].as_array().into_iter().flatten().filter_map(|p| Some((p["body"].as_u64()? as usize, v3(&p["p"]), v3(&p["to"])))).filter(|p| p.0 < n).collect();
    Ok((World { bodies, size: a["size"].as_f64().unwrap_or(1.0).max(1e-4) }, Job { rules, gears, pull }))
}

pub fn call(a: &Value) -> Result<Value, ApiError> {
    let (from, job) = read(a)?;
    let on = vec![true; job.rules.len()];
    let (mut w, mut e) = job.solve(&from, &on);
    if e < NEAR * NEAR && !job.pull.is_empty() {
        w = job.drag(w);
        e = job.hard(&w, &on, &|_| true, &[]).iter().map(|r| r.r * r.r).sum();
    }
    if e >= NEAR * NEAR {
        return Ok(json!({"clash": core(&job, &from).into_iter().map(|(i, g)| json!({"rule": i, "off": g})).collect::<Vec<_>>(), "miss": e.sqrt()}));
    }
    let mut out = json!({
        "bodies": w.bodies.iter().map(|b| json!({"m": b.m, "t": b.t})).collect::<Vec<_>>(),
        "values": job.rules.iter().map(|r| match r.what { What::Hinge => json!(w.value(r) / DEG), What::Rail => json!(w.value(r)), _ => Value::Null }).collect::<Vec<_>>(),
        "sense": job.rules.iter().map(|r| w.sense(r)).collect::<Vec<_>>(),
        "pull": job.pull.iter().map(|(b, p, to)| w.pulled(*b, *p, *to, 1.0).iter().map(|r| r.r * r.r).sum::<f64>().sqrt()).collect::<Vec<_>>(),
    });
    if a["free"] == true {
        let (f, all) = (freedom(&w, &job, true), freedom(&w, &job, false));
        out["free"] = json!({"count": all.n, "loose": f.n, "tied": all.pairs.iter().zip(&f.pairs).map(|(a, b)| a == b).collect::<Vec<_>>(), "each": f.each.iter().zip(&f.own).map(|(l, s)| if l.is_empty() { Value::Null } else { motion(l, s, w.size) }).collect::<Vec<_>>()});
    }
    Ok(out)
}
