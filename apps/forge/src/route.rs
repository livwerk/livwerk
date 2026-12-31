use crate::feel::{find, moved, xf};
use crate::route_room::{Room, arc, tangent};
use crate::script::Core;
use crate::solid::Memo;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;

const DIRS: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
const MANY: usize = 60;
const NONE: u32 = u32::MAX;

struct End {
    p: V3,
    d: Option<V3>,
    own: Option<usize>,
}

struct Want {
    r: f32,
    bend: f32,
    clear: f32,
    loose: bool,
    ends: [End; 2],
    lines: [Vec<f32>; 3],
}

struct Tip {
    at: V3,
    long: f32,
}

struct Found {
    at: Vec<V3>,
}

fn axis(d: V3) -> Option<usize> {
    DIRS.iter().position(|a| dot(*a, d) > 0.999_99)
}

fn tip(room: &Room, e: &End, bend: f32, need: f32) -> Result<Tip, Value> {
    let Some(d) = e.d else { return Ok(Tip { at: e.p, long: 0.0 }) };
    let mut long = if axis(d).is_some() { bend } else { bend * 2.42 } + 1e-3;
    let step = (need * 0.25).max(0.004);
    for _ in 0..400 {
        let at = madd(e.p, d, long);
        if let Some(n) = room.near(e.p, at, need, e.own, false) {
            return Err(json!({"why": "mouth", "at": n.at, "who": n.who, "have": dist(e.p, n.at), "want": long}));
        }
        if e.own.is_none_or(|_| room.free(at, at, need)) {
            return Ok(Tip { at, long });
        }
        long += step;
    }
    Err(json!({"why": "mouth", "at": e.p, "who": e.own, "have": 0.0, "want": long}))
}

fn lines(room: &Room, want: &Want, tips: &[Tip; 2], bend: f32, need: f32) -> [Vec<f32>; 3] {
    let off = [need + 1e-4, ((need + 0.4143 * bend) / 1.4143).max(need) + 1e-4];
    let ext = 2.0 * (bend + need) + 0.05;
    [0, 1, 2].map(|k| {
        let ends = [tips[0].at[k], tips[1].at[k]];
        let lo = if k == 1 { room.lo[1] + need } else { room.lo[k] - ext }.min(ends[0]).min(ends[1]);
        let hi = (room.hi[k] + ext).max(ends[0]).max(ends[1]);
        let mut out: Vec<f32> = Vec::new();
        let mut take = |v: f32, near: f32| if v >= lo - 1e-6 && v <= hi + 1e-6 && out.len() < MANY && !out.iter().any(|o| (o - v).abs() < near) { out.push(v) };
        ends.iter().for_each(|v| take(*v, 1e-6));
        want.lines[k].iter().for_each(|v| take(*v, 1e-5));
        let mut wide: Vec<&crate::route_room::Thing> = room.things.iter().collect();
        wide.sort_by(|a, b| dist(b.lo, b.hi).total_cmp(&dist(a.lo, a.hi)));
        for t in wide {
            off.iter().for_each(|w| { take(t.lo[k] - w, 4e-4); take(t.hi[k] + w, 4e-4) });
        }
        for (at, side, area) in &room.faces[k] {
            if *area > need * need {
                off.iter().for_each(|w| take(at + side * w, 4e-4));
            }
        }
        let step = (hi - lo) / 12.0;
        (0..=12).for_each(|i| take(lo + step * i as f32, step * 0.6));
        out.sort_by(f32::total_cmp);
        out
    })
}

struct Grid<'a> {
    room: &'a Room,
    at: [Vec<f32>; 3],
    bend: f32,
    need: f32,
    edges: Vec<u8>,
    arcs: HashMap<(u32, u8, u8), bool>,
}

impl Grid<'_> {
    fn node(&self, i: [usize; 3]) -> u32 {
        ((i[0] * self.at[1].len() + i[1]) * self.at[2].len() + i[2]) as u32
    }
    fn spot(&self, n: u32) -> [usize; 3] {
        let (b, c) = (self.at[1].len(), self.at[2].len());
        let n = n as usize;
        [n / (b * c), n / c % b, n % c]
    }
    fn point(&self, i: [usize; 3]) -> V3 {
        [0, 1, 2].map(|k| self.at[k][i[k]])
    }
    fn find(&self, p: V3) -> [usize; 3] {
        [0, 1, 2].map(|k| (0..self.at[k].len()).min_by(|a, b| (self.at[k][*a] - p[k]).abs().total_cmp(&(self.at[k][*b] - p[k]).abs())).unwrap_or(0))
    }
    fn edge(&mut self, low: [usize; 3], k: usize) -> u8 {
        let e = self.node(low) as usize * 3 + k;
        if self.edges[e] == 0 {
            let mut high = low;
            high[k] += 1;
            let got = self.room.near(self.point(low), self.point(high), self.need + 0.05, None, false);
            self.edges[e] = match got { Some(n) if n.d < self.need => 1, Some(_) => 2, None => 3 };
        }
        self.edges[e]
    }
    fn arc(&mut self, n: u32, a: usize, b: usize) -> bool {
        let p = self.point(self.spot(n));
        let (room, bend, need) = (self.room, self.bend, self.need);
        *self.arcs.entry((n, a as u8, b as u8)).or_insert_with(|| room.turns(p, DIRS[a], DIRS[b], bend, need))
    }
}

fn search(room: &Room, want: &Want, bend: f32, need: f32) -> Result<Found, Value> {
    let tips = [tip(room, &want.ends[0], bend, need)?, tip(room, &want.ends[1], bend, need)?];
    let at = lines(room, want, &tips, bend, need);
    let size = at[0].len() * at[1].len() * at[2].len();
    let mut g = Grid { room, at, bend, need, edges: vec![0; size * 3], arcs: HashMap::new() };
    let (from, to) = (g.node(g.find(tips[0].at)), g.node(g.find(tips[1].at)));
    let goal = tips[1].at;
    let last = want.ends[1].d.map(|d| mul(d, -1.0));
    let first = want.ends[0].d;
    let corner = bend * 2.0 + 0.12;
    let mut best = vec![f32::INFINITY; size * 6];
    let mut prev = vec![NONE; size * 6];
    let mut heap = BinaryHeap::new();
    let mut close = (dist(tips[0].at, goal), tips[0].at);
    let mut done: Option<(f32, u32)> = None;
    let far = |p: V3| (0..3).map(|k| (p[k] - goal[k]).abs()).sum::<f32>();
    let key = |x: f32| Reverse((x * 1e5) as u64);
    let mut seeds = Some(from);
    let mut left = 4_000_000usize;
    while let Some((n, inc, cost, state)) = seeds.take().map(|n| (n, None, 0.0, NONE)).or_else(|| loop {
        let (Reverse(k), s): (Reverse<u64>, u32) = heap.pop()?;
        let (n, d) = (s / 6, (s % 6) as usize);
        let c = best[s as usize];
        if done.is_some_and(|x| k as f32 * 1e-5 > x.0) {
            return None;
        }
        if k <= ((c + far(g.point(g.spot(n)))) * 1e5) as u64 + 2 {
            break Some((n, Some(d), c, s));
        }
    }) {
        let i = g.spot(n);
        for b in 0..6 {
            let lead = match inc {
                Some(a) if a / 2 == b / 2 => continue,
                Some(a) => { if !g.arc(n, a, b) { continue } bend }
                None => match first {
                    Some(d) if dot(d, DIRS[b]) < -0.6 => continue,
                    Some(d) if dot(d, DIRS[b]) > 0.999_99 => 0.0,
                    Some(d) => { if !room.turns(g.point(i), d, DIRS[b], bend, need) { continue } tangent(d, DIRS[b], bend) }
                    None => 0.0,
                },
            };
            let base = cost + if lead > 0.0 { corner } else { 0.0 };
            let (k, up) = (b / 2, b % 2 == 0);
            let (mut j, mut long, mut spent) = (i, 0.0f32, 0.0f32);
            loop {
                if if up { j[k] + 1 >= g.at[k].len() } else { j[k] == 0 } {
                    break;
                }
                let mut next = j;
                if up { next[k] += 1 } else { next[k] -= 1 }
                let kind = g.edge(if up { j } else { next }, k);
                left = left.saturating_sub(1);
                if kind == 1 || left == 0 {
                    break;
                }
                let d = (g.at[k][j[k]] - g.at[k][next[k]]).abs();
                (long, spent, j) = (long + d, spent + d * if kind == 2 { 1.0 } else { 1.25 }, next);
                let m = g.node(j);
                let p = g.point(j);
                if m == to {
                    let end = match last { None => Some(0.0), Some(f) if dot(f, DIRS[b]) > 0.999_99 => Some(0.0), Some(f) if dot(f, DIRS[b]) < -0.6 => None, Some(f) => Some(tangent(DIRS[b], f, bend)) };
                    if let Some(t) = end.filter(|t| long + 1e-5 >= lead + t && (*t == 0.0 || room.turns(p, DIRS[b], last.unwrap_or(DIRS[b]), bend, need))) {
                        let c = base + spent + if t > 0.0 { corner } else { 0.0 };
                        if done.is_none_or(|x| c < x.0) {
                            done = Some((c, state));
                        }
                    }
                }
                if long + 1e-5 < lead + bend {
                    continue;
                }
                let (s, c) = (m as usize * 6 + b, base + spent);
                if c < best[s] - 1e-6 {
                    (best[s], prev[s]) = (c, state);
                    heap.push((key(c + far(p)), s as u32));
                    let away = dist(p, goal);
                    if away < close.0 {
                        close = (away, p);
                    }
                }
            }
        }
    }
    let Some((_, mut s)) = done else {
        let n = room.near(close.1, close.1, f32::MAX, None, false);
        return Err(json!({"why": "shut", "at": close.1, "who": n.map(|n| n.who), "have": close.0}));
    };
    let mut out = vec![goal];
    while s != NONE {
        out.push(g.point(g.spot(s / 6)));
        s = prev[s as usize];
    }
    out.push(tips[0].at);
    out.reverse();
    if tips[0].long > 0.0 { out.insert(0, want.ends[0].p) }
    if tips[1].long > 0.0 { out.push(want.ends[1].p) }
    Ok(Found { at: straight(out) })
}

fn straight(l: Vec<V3>) -> Vec<V3> {
    let mut out: Vec<V3> = Vec::new();
    for p in l {
        if out.last().is_some_and(|q| dist(*q, p) < 1e-6) {
            continue;
        }
        if let [.., a, b] = out[..] && dot(norm_or(sub(b, a), X), norm_or(sub(p, b), X)) > 0.999_999 {
            out.pop();
        }
        out.push(p);
    }
    out
}

fn fits(room: &Room, want: &Want, l: &[V3], bend: f32, need: f32) -> bool {
    let d: Vec<V3> = l.windows(2).map(|w| norm_or(sub(w[1], w[0]), X)).collect();
    let t: Vec<f32> = (0..l.len()).map(|i| if i == 0 || i + 1 == l.len() { 0.0 } else { tangent(d[i - 1], d[i], bend) }).collect();
    let n = d.len();
    (0..n).all(|i| {
        let own = (i == 0 && want.ends[0].d.is_some()) || (i + 1 == n && want.ends[1].d.is_some());
        dist(l[i], l[i + 1]) + 1e-5 >= t[i] + t[i + 1] && (own || room.free(l[i], l[i + 1], need)) && (i == 0 || dot(d[i - 1], d[i]) > -0.6 && room.turns(l[i], d[i - 1], d[i], bend, need))
    })
}

fn pulled(room: &Room, want: &Want, mut l: Vec<V3>, bend: f32, need: f32) -> Vec<V3> {
    let (a, z) = (1 + want.ends[0].d.is_some() as usize, 1 + want.ends[1].d.is_some() as usize);
    for _ in 0..24 {
        let mut moved = false;
        let mut i = a;
        while i + z < l.len() {
            let mut cut = l.clone();
            cut.remove(i);
            if fits(room, want, &cut, bend, need) {
                (l, moved) = (cut, true);
                continue;
            }
            let (p, q) = (l[i - 1], l[i + 1]);
            let on = madd(p, sub(q, p), (dot(sub(l[i], p), sub(q, p)) / dot(sub(q, p), sub(q, p)).max(1e-12)).clamp(0.1, 0.9));
            for k in [0.6, 0.3, 0.12] {
                let mut slid = l.clone();
                slid[i] = lerp(l[i], on, k);
                if dist(slid[i], l[i]) > 1e-3 && fits(room, want, &slid, bend, need) {
                    (l, moved) = (slid, true);
                    break;
                }
            }
            i += 1;
        }
        if !moved {
            break;
        }
    }
    l
}

fn told(room: &Room, want: &Want, l: Vec<V3>) -> Value {
    let (bend, n) = (want.bend, l.len());
    let mut out = vec![l[0]];
    let mut least: Option<crate::route_room::Near> = None;
    let mut turned = 0;
    for i in 1..n - 1 {
        let (a, b) = (norm_or(sub(l[i], l[i - 1]), X), norm_or(sub(l[i + 1], l[i]), X));
        let steps = ((engine_core_base::fm::acosf(dot(a, b).clamp(-1.0, 1.0)).to_degrees() / 9.0).ceil() as usize).max(2);
        out.extend(arc(l[i], a, b, bend, steps));
        turned += (dot(a, b) < 0.999_99) as usize;
    }
    out.push(l[n - 1]);
    let (skip, cut) = (want.ends[0].d.is_some(), want.ends[1].d.is_some());
    for i in skip as usize..n - 1 - cut as usize {
        if let Some(x) = room.near(l[i], l[i + 1], least.as_ref().map_or(1.0, |x| x.d), None, false) {
            least = Some(x);
        }
    }
    json!({"path": out, "bends": turned, "long": out.windows(2).map(|w| dist(w[0], w[1])).sum::<f32>(), "least": least.as_ref().map(|x| x.d - want.r), "who": least.map(|x| x.who)})
}

fn why(room: &Room, want: &Want, need: f32, bad: Value) -> Value {
    let thin = (want.bend * 0.02).min(1e-3);
    let climb = |hi: f32, go: &dyn Fn(f32) -> Option<Found>| {
        let (mut lo, mut hi, mut got) = (0.0, hi, None);
        for _ in 0..7 {
            let mid = (lo + hi) * 0.5;
            match go(mid) { Some(f) => (lo, got) = (mid, Some(f)), None => hi = mid }
        }
        got.map(|f| (lo, f))
    };
    if want.bend > thin && search(room, want, thin, need).is_ok() {
        return match climb(want.bend, &|b| search(room, want, b.max(thin), need).ok()) {
            Some((b, f)) => {
                let l = &f.at;
                let at = (1..l.len() - 1).min_by(|i, j| { let s = |i: usize| dist(l[i], l[i - 1]).min(dist(l[i], l[i + 1])); s(*i).total_cmp(&s(*j)) }).map_or(l[0], |i| l[i]);
                json!({"why": "bend", "at": at, "have": b, "want": want.bend, "who": room.near(at, at, f32::MAX, None, false).map(|n| n.who)})
            }
            None => bad,
        };
    }
    let Some((w, f)) = climb(need, &|w| search(room, want, thin, w.max(2e-4)).ok()) else { return bad };
    let (skip, cut) = (want.ends[0].d.is_some() as usize, want.ends[1].d.is_some() as usize);
    let mut tight: Option<(f32, crate::route_room::Near, Option<usize>)> = None;
    for i in skip..f.at.len() - 1 - cut {
        let (a, b) = (f.at[i], f.at[i + 1]);
        let n = ((dist(a, b) / (w * 0.5).max(1e-3)).ceil() as usize).clamp(1, 200);
        for k in 0..=n {
            let p = lerp(a, b, k as f32 / n as f32);
            let Some(x) = room.near(p, p, need, None, false) else { continue };
            let far = room.across(p, x.on, need * 4.0);
            let wide = x.d + far.map_or(need * 8.0, |f| f.0);
            if tight.as_ref().is_none_or(|t| wide < t.0) {
                tight = Some((wide, x, far.map(|f| f.1)));
            }
        }
    }
    match tight {
        Some((wide, n, with)) => json!({"why": "narrow", "at": n.at, "have": wide.min(w * 2.0 + 1e-3), "want": need * 2.0, "who": n.who, "with": with}),
        None => bad,
    }
}

static ROUTED: Memo<Arc<Value>> = Memo::new();

pub fn call(core: &Core, a: &Value) -> Result<Value, ApiError> {
    let mut h = crate::digest::Hash::default();
    crate::digest::Sink::text(&mut h, &format!("route1{a}"));
    let key = h.end();
    let kept = core.keep.as_ref().map(|k| (k, k.own(key)));
    let got = match ROUTED.get(key).or_else(|| kept.as_ref().and_then(|(k, h)| k.load(*h, "r")).and_then(|b| serde_json::from_slice(&b).ok()).map(Arc::new)) {
        Some(v) => v,
        None => {
            let v = Arc::new(fresh(a)?);
            if let Some((k, h)) = kept {
                k.save(h, "r", v.to_string().as_bytes());
            }
            v
        }
    };
    ROUTED.put(key, got.clone());
    Ok((*got).clone())
}

fn fresh(a: &Value) -> Result<Value, ApiError> {
    let room = Room::new(a["on"].as_array().into_iter().flatten().map(|o| Ok(moved(&*find(o)?, &xf(&o["frame"])))).collect::<Result<Vec<_>, ApiError>>()?);
    let num = |k: &str| a[k].as_f64().unwrap_or(0.0) as f32;
    let v3 = |v: &Value| [0, 1, 2].map(|k| v[k].as_f64().unwrap_or(0.0) as f32);
    let end = |e: &Value| End { p: v3(&e["p"]), d: e["d"].is_array().then(|| norm_or(v3(&e["d"]), Y)), own: e["own"].as_u64().map(|x| x as usize) };
    let want = Want { r: num("r").max(1e-4), bend: num("bend").max(1e-4), clear: num("clear").max(0.0), loose: a["loose"] == true, ends: [end(&a["ends"][0]), end(&a["ends"][1])], lines: [0, 1, 2].map(|k| a["lines"][k].as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect()) };
    let need = want.r + want.clear;
    for (i, e) in want.ends.iter().enumerate() {
        if let Some(who) = room.inside(madd(e.p, e.d.unwrap_or(Y), 1e-4), None) {
            return Ok(json!({"why": "buried", "end": i, "who": who, "at": e.p}));
        }
    }
    Ok(match search(&room, &want, want.bend, need) {
        Ok(f) => { let l = if want.loose { pulled(&room, &want, f.at, want.bend, need) } else { f.at }; told(&room, &want, l) }
        Err(bad) => if bad["why"] == "mouth" { bad } else { why(&room, &want, need, bad) },
    })
}
