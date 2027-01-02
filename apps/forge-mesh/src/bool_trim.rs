use crate::bool_isect::{P3, dot, sub};
use crate::bool_net::{Net, area, len, prev};
use crate::bool_zone::{Cloth, low, zones};

pub const SHORT: f64 = 3e-5;
const THIN: f64 = 1e-5;

fn hot(net: &Net) -> Vec<u32> {
    net.live().filter(|t| net.hot[*t as usize]).collect()
}

fn rank(net: &Net, h: u32) -> usize {
    net.fan(h).into_iter().filter(|e| net.tag[*e as usize / 3] != net.tag[net.twin(*e) as usize / 3]).count()
}

fn moved(net: &Net, h: u32) -> Vec<(u32, [P3; 3], [P3; 3])> {
    let (g, v) = (net.twin(h), net.at(net.b(h)));
    net.fan(h).into_iter().filter(|x| x / 3 != h / 3 && x / 3 != g / 3).map(|x| {
        let p = [net.at(net.a(x)), net.at(net.b(x)), net.at(net.a(prev(x)))];
        (x / 3, p, [v, p[1], p[2]])
    }).collect()
}

fn shorts(net: &mut Net, short: f64) -> usize {
    let mut todo: Vec<(f64, u32)> = hot(net).into_iter().flat_map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).filter(|h| *h < net.twin(*h) || !net.hot[net.twin(*h) as usize / 3]).map(|h| (net.long(h), h)).filter(|x| x.0 < short).collect();
    todo.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut n = 0;
    for (_, h) in todo {
        if !net.alive(h) || net.long(h) >= short {
            continue;
        }
        let g = net.twin(h);
        let ways = if rank(net, h) <= rank(net, g) { [h, g] } else { [g, h] };
        let good = |net: &Net, e: u32| moved(net, e).into_iter().all(|(_, p, q)| {
            let (m, n) = (area(p), area(q));
            low(p) < short || dot(m, n) > 0.5 * len(m) * len(n)
        });
        let pick = ways.into_iter().find(|e| good(net, *e)).or((net.long(h) < 1.5e-5).then_some(ways[0]));
        if let Some(e) = pick {
            net.squash(e);
            n += 1;
        }
    }
    n
}

fn straight(net: &Net, e: u32, f: u32) -> bool {
    let (p, a, b) = (net.at(net.a(e)), net.at(net.b(e)), net.at(net.b(f)));
    let d = sub(b, a);
    let s = dot(sub(p, a), d) / dot(d, d).max(1e-300);
    let off = len(sub(p, [0, 1, 2].map(|k| a[k] + d[k] * s)));
    s > 0.0 && s < 1.0 && off <= (net.long(e).min(net.long(f)) * 2e-3).clamp(1.5e-6, 2e-5)
}

fn flats(net: &mut Net) -> usize {
    let mut vs: Vec<u32> = hot(net).into_iter().flat_map(|t| net.tri[t as usize]).collect();
    vs.sort_unstable();
    vs.dedup();
    let mut n = 0;
    for v in vs {
        let h = net.head[v as usize];
        if !net.alive(h) || net.a(h) != v {
            continue;
        }
        let fan = net.fan(h);
        let tag = |e: u32| net.tag[e as usize / 3];
        let rims: Vec<u32> = fan.iter().copied().filter(|e| tag(*e) != tag(net.twin(*e))).collect();
        let can = match rims.len() {
            0 => fan.clone(),
            2 if straight(net, rims[0], rims[1]) => rims,
            _ => continue,
        };
        let mut sums: Vec<(u32, P3)> = Vec::new();
        for e in &fan {
            let c = area(net.corners(e / 3));
            match sums.iter_mut().find(|s| s.0 == tag(*e)) {
                Some(s) => (0..3).for_each(|k| s.1[k] += c[k]),
                None => sums.push((tag(*e), c)),
            }
        }
        let worst = fan.iter().map(|e| low(net.corners(e / 3))).fold(f64::INFINITY, f64::min).min(THIN);
        let score = |e: u32| moved(net, e).into_iter().map(|(t, _, q)| {
            let (c, s) = (area(q), sums.iter().find(|s| s.0 == net.tag[t as usize]).map_or([0.0; 3], |s| s.1));
            let tall = low(q);
            if dot(c, s) <= 0.9 * len(c) * len(s) || tall < worst { -1.0 } else { tall / len(sub(q[1], q[0])).max(len(sub(q[2], q[0]))).max(len(sub(q[2], q[1]))) }
        }).fold(f64::INFINITY, f64::min);
        let mut order: Vec<(f64, u32)> = can.into_iter().map(|e| (score(e), e)).filter(|x| x.0 > 0.0).collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let pick = order.into_iter().map(|x| x.1).find(|e| net.knot(*e).is_none());
        if let Some(e) = pick {
            net.fold(e);
            n += 1;
        }
    }
    n
}

fn swap(net: &mut Net, h: u32) -> bool {
    let g = net.twin(h);
    let (c, d) = (net.a(prev(h)), net.a(prev(g)));
    if c == d {
        return false;
    }
    let (pa, pb, pc, pd) = (net.at(net.a(h)), net.at(net.b(h)), net.at(c), net.at(d));
    let (n0, n1, m0, m1) = (area([pa, pb, pc]), area([pb, pa, pd]), area([pc, pd, pb]), area([pd, pc, pa]));
    let [l0, l1, k0, k1] = [n0, n1, m0, m1].map(len);
    let (t, s) = (h as usize / 3, g as usize / 3);
    let tags = [net.tag[t], net.tag[s]];
    let set = |net: &mut Net, x: u32, y: u32| {
        (net.tag[t], net.tag[s]) = (x, y);
        (net.hot[t], net.hot[s]) = (true, true);
    };
    let up = |m: P3, k: f64, n: P3, l: f64| dot(m, n) > 0.9 * k * l;
    let long = net.long(h);
    for (l, m, n, k, tag) in [(l0, pc, n1, l1, tags[1]), (l1, pd, n0, l0, tags[0])] {
        let tall = l / long;
        if tall < THIN && len(sub(m, pa)).max(len(sub(m, pb))) < long && up(m0, k0, n, k) && up(m1, k1, n, k) && low([pc, pd, pb]).min(low([pd, pc, pa])) > tall * 1.5 && net.joined(c, d).is_none() {
            net.flip(h);
            set(net, tag, tag);
            return true;
        }
    }
    let big = l0.max(l1).max(k0).max(k1);
    if dot(n0, sub(pd, pa)).abs() > big * 2.0 * THIN {
        return false;
    }
    let (was, now) = (l0 + l1, k0 + k1);
    if now < was * (1.0 - 1e-3) - 1e-13 {
        let side = |m: P3| if l0 < l1 * 1e-3 { tags[1] } else if l1 < l0 * 1e-3 { tags[0] } else if dot(m, n0) / l0 >= dot(m, n1) / l1 { tags[0] } else { tags[1] };
        let (x, y) = (side(m0), side(m1));
        let twice = net.joined(c, d);
        net.flip(h);
        set(net, x, y);
        if let Some(e) = twice {
            net.cut2(t as u32 * 3, e);
        }
        return true;
    }
    if now > was * (1.0 + 1e-7) + 1e-15 {
        return false;
    }
    if tags[0] == tags[1] && net.hot[t] && net.hot[s] {
        let (cc, dd) = (dot(sub(pa, pc), sub(pb, pc)), dot(sub(pa, pd), sub(pb, pd)));
        let n = [0, 1, 2].map(|k| n0[k] + n1[k]);
        let sum = len(n);
        if cc * l1 + dd * l0 >= -1e-9 * was * (cc.abs() + dd.abs()) || !up(m0, k0, n, sum) || !up(m1, k1, n, sum) || low([pc, pd, pb]).min(low([pd, pc, pa])) < low([pa, pb, pc]).min(low([pb, pa, pd])) * 0.5 || net.joined(c, d).is_some() {
            return false;
        }
        net.flip(h);
        return true;
    }
    false
}

fn turns(net: &mut Net) -> usize {
    let mut todo: Vec<u32> = hot(net).into_iter().flat_map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).filter(|h| *h < net.twin(*h) || !net.hot[net.twin(*h) as usize / 3]).collect();
    let (mut left, mut n) = (todo.len() * 12 + 100, 0);
    while let Some(h) = todo.pop() {
        left -= 1;
        if left == 0 {
            break;
        }
        if net.alive(h) && swap(net, h) {
            n += 1;
            let g = net.twin(h);
            todo.extend([h / 3, g / 3].into_iter().flat_map(|t| [t * 3, t * 3 + 1, t * 3 + 2]));
        }
    }
    n
}

fn crumbs(net: &mut Net) {
    for l in net.parts() {
        if !l.iter().any(|t| net.hot[*t as usize]) {
            continue;
        }
        let o = net.corners(l[0])[0];
        let (mut size, mut skin) = (0.0, 0.0);
        for t in &l {
            let p = net.corners(*t);
            let c = area(p);
            size += dot(sub(p[0], o), c) / 6.0;
            skin += len(c) * 0.5;
        }
        if size.abs() <= skin * 0.75e-5 {
            l.iter().for_each(|t| net.dead[*t as usize] = true);
        }
    }
}

pub fn trim(net: &mut Net, cloth: &Cloth, short: f64) {
    zones(net, cloth);
    shorts(net, short);
    crumbs(net);
    zones(net, cloth);
    for _ in 0..8 {
        if shorts(net, short) + flats(net) + turns(net) == 0 {
            break;
        }
    }
    crumbs(net);
}
