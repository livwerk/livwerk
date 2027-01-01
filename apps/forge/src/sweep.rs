use crate::ask::{find, r, rv};
use crate::bite::{bite, graze};
use crate::gap::gap;
use crate::solid::Put;
use crate::space::World;
use crate::touch::meet;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::HashMap;

const FINE: f32 = 3e-4;
const RUB: f32 = 2e-3;

struct Step {
    at: HashMap<u32, (usize, Xf)>,
    puts: HashMap<u32, Put>,
}

struct Met {
    a: u32,
    b: u32,
    deep: f32,
    more: f32,
    bad: bool,
    at: V3,
}

type Rest = HashMap<(u32, u32), f32>;

fn still(x: &Xf) -> bool {
    [(x.x, [1.0, 0.0, 0.0]), (x.y, Y), (x.z, [0.0, 0.0, 1.0]), (x.t, [0.0; 3])].iter().all(|(a, b)| dist(*a, *b) < 1e-6)
}

fn step(w: &World, groups: &[Vec<u32>], p: &Value) -> Result<Step, ApiError> {
    let mut at = HashMap::new();
    for m in p.as_array().into_iter().flatten() {
        let g = m[0].as_u64().unwrap_or(u64::MAX) as usize;
        let n: Vec<f32> = m[1].as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
        let (Some(own), true) = (groups.get(g), n.len() == 12) else { return Err(ApiError::bad_args("Each poses entry must be [group index, 12 numbers]")) };
        let c = |k: usize| [n[k * 3], n[k * 3 + 1], n[k * 3 + 2]];
        let x = Xf { x: c(0), y: c(1), z: c(2), t: c(3) };
        if !still(&x) {
            own.iter().for_each(|i| { at.insert(*i, (g, x)); });
        }
    }
    let puts = at.iter().map(|(i, (_, x))| { let n = &w.nodes[*i as usize]; (*i, Put::new(&n.put.s, x.mul(n.put.x))) }).collect();
    Ok(Step { at, puts })
}

fn close(a: &Put, b: &Put, d: f32) -> bool {
    !a.apart(b, d)
}

fn near(w: &World, own: &[u32], group: &dyn Fn(u32) -> usize, s: &Step, extra: f32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for &i in own {
        let p = s.puts.get(&i).unwrap_or(&w.nodes[i as usize].put);
        w.near(sub(p.lo, [extra; 3]), add(p.hi, [extra; 3]), |j| if own.binary_search(&j).is_err() { out.push((i, j)) });
        out.extend(own.iter().copied().filter(|j| *j < i && group(*j) != group(i) && close(p, s.puts.get(j).unwrap_or(&w.nodes[*j as usize].put), extra)).map(|j| (i, j)));
    }
    out
}

fn clash(w: &World, s: &Step, pairs: &[(u32, u32)], rest: Option<&Rest>) -> Vec<Met> {
    let put = |i: u32| s.puts.get(&i).unwrap_or(&w.nodes[i as usize].put);
    let way = |i: u32| s.at.get(&i).map_or(Xf::ID, |a| a.1);
    let same = |a: Xf, b: Xf| [(a.x, b.x), (a.y, b.y), (a.z, b.z), (a.t, b.t)].iter().all(|(p, q)| dist(*p, *q) < 1e-5);
    pairs.iter().filter(|(i, j)| rest.is_none() || !same(way(*i), way(*j))).filter_map(|&(i, j)| {
        let (p, q) = (put(i), put(j));
        let was = rest.and_then(|r| r.get(&(i, j))).copied().unwrap_or(0.0);
        let far = || meet(p, q, w.flush).filter(|m| m.deep > 0.0).map(|m| (m.deep, m.at));
        let (thick, room) = match bite(p, q) {
            Some(b) => (Some(b), graze(p, q)),
            None => (far(), (p.size().min(q.size()) * 0.02).clamp(0.003, 0.02)),
        };
        let (d, at) = thick.filter(|t| t.0 > 0.0)?;
        let bad = rest.is_some() && d > was * 1.3 + room;
        Some(Met { a: i, b: j, deep: if bad { far().map_or(d, |m| m.0.max(d)) } else { d }, more: d - was, bad, at })
    }).collect()
}

fn corners(lo: V3, hi: V3) -> [V3; 8] {
    std::array::from_fn(|k| [0, 1, 2].map(|a| if k >> a & 1 == 1 { hi[a] } else { lo[a] }))
}

fn open(w: &World, own: &[u32], group: &dyn Fn(u32) -> usize, a: &Step, b: &Step, rest: &Rest, skip: &[u32]) -> bool {
    let go = |i: u32| {
        let (x, y) = (a.at.get(&i).map_or(Xf::ID, |s| s.1), b.at.get(&i).map_or(Xf::ID, |s| s.1));
        y.mul(x.inverse().unwrap_or(Xf::ID))
    };
    let (pa, pb) = (|i: u32| a.puts.get(&i).unwrap_or(&w.nodes[i as usize].put), |i: u32| b.puts.get(&i).unwrap_or(&w.nodes[i as usize].put));
    let ways: HashMap<u32, Xf> = own.iter().map(|i| (*i, go(*i))).collect();
    let gone = |x: &Xf, y: &Xf, lo: V3, hi: V3| corners(lo, hi).iter().map(|c| dist(x.point(*c), y.point(*c))).fold(0f32, f32::max) * 1.03;
    let far = own.iter().map(|i| { let p = pa(*i); gone(&ways[i], &Xf::ID, p.lo, p.hi) }).fold(0f32, f32::max);
    near(w, own, group, a, far * 2.0).into_iter().filter(|(_, j)| skip.binary_search(j).is_err()).any(|(i, j)| {
        let (p, q) = (pa(i), pa(j));
        let (x, y) = (ways[&i], ways.get(&j).copied().unwrap_or(Xf::ID));
        let mut d = gone(&x, &y, p.lo, p.hi);
        for _ in 0..4 {
            let (lo, hi) = ([0, 1, 2].map(|k| p.lo[k].max(q.lo[k]) - d), [0, 1, 2].map(|k| p.hi[k].min(q.hi[k]) + d));
            if (0..3).any(|k| lo[k] > hi[k]) {
                return false;
            }
            d = d.min(gone(&x, &y, lo, hi));
        }
        if d <= if rest.contains_key(&(i, j)) { RUB } else { FINE } {
            return false;
        }
        let one = gap(p, q, d).map_or(d, |g| g.d);
        one < d && one + gap(pb(i), pb(j), d).map_or(d, |g| g.d) <= d
    })
}

pub fn sweep(w: &World, a: &Value) -> Result<Value, ApiError> {
    let groups = a["groups"].as_array().into_iter().flatten().map(|g| find(w, g)).collect::<Result<Vec<_>, _>>()?;
    let mut of: HashMap<u32, usize> = HashMap::new();
    groups.iter().enumerate().for_each(|(k, l)| l.iter().for_each(|i| { of.insert(*i, k); }));
    let mut own: Vec<u32> = of.keys().copied().collect();
    own.sort_unstable();
    let skip = if a["skip"].as_array().is_some_and(|l| !l.is_empty()) { find(w, &a["skip"])? } else { Vec::new() };
    own.retain(|i| skip.binary_search(i).is_err());
    let group = |i: u32| of.get(&i).copied().unwrap_or(usize::MAX);
    let home = Step { at: HashMap::new(), puts: HashMap::new() };
    let rest: Rest = match a["rest"].as_array() {
        Some(l) => l.iter().filter_map(|x| Some(((x[0].as_u64()? as u32, x[1].as_u64()? as u32), x[2].as_f64()? as f32))).collect(),
        None => {
            let pairs = near(w, &own, &group, &home, 1e-4);
            let thick: Rest = clash(w, &home, &pairs, None).into_iter().map(|m| ((m.a, m.b), m.deep)).collect();
            pairs.into_iter().filter_map(|k| thick.get(&k).copied().or_else(|| gap(&w.nodes[k.0 as usize].put, &w.nodes[k.1 as usize].put, 1e-4).map(|_| 0.0)).map(|d| (k, d))).collect()
        }
    };
    let list = a["poses"].as_array().map_or(&[][..], |l| l.as_slice());
    let steps = crate::par::rows(list.len() as u32, &|k| step(w, &groups, &list[k as usize])).into_iter().collect::<Result<Vec<_>, _>>()?;
    let look: Vec<usize> = a["look"].as_array().into_iter().flatten().filter_map(|x| x.as_u64().map(|x| x as usize)).filter(|k| *k < steps.len()).collect();
    let met = crate::par::rows(look.len() as u32, &|n| {
        let s = &steps[look[n as usize]];
        clash(w, s, &near(w, &own, &group, s, 0.0).into_iter().filter(|p| skip.binary_search(&p.0).is_err() && skip.binary_search(&p.1).is_err()).collect::<Vec<_>>(), Some(&rest))
    });
    let pairs: Vec<[usize; 2]> = a["pairs"].as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_u64()? as usize, p[1].as_u64()? as usize])).filter(|p| p.iter().all(|k| *k < steps.len())).collect();
    let loose = crate::par::rows(pairs.len() as u32, &|n| { let [x, y] = pairs[n as usize]; open(w, &own, &group, &steps[x], &steps[y], &rest, &skip) });
    let hits = met.into_iter().map(|l| {
        let most = l.iter().fold(0f32, |m, x| m.max(x.more));
        let hit = l.into_iter().filter(|m| m.bad).max_by(|a, b| a.more.total_cmp(&b.more)).map(|m| json!({"part": w.name(m.a as usize), "hits": w.name(m.b as usize), "deep": r(m.deep), "at": rv(m.at)}));
        json!({"most": most, "hit": hit})
    }).collect::<Vec<_>>();
    let mut before: Vec<(f32, u32, u32)> = rest.iter().filter(|((i, j), d)| **d > graze(&w.nodes[*i as usize].put, &w.nodes[*j as usize].put)).map(|((i, j), d)| (*d, *i, *j)).collect();
    before.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(json!({"before": before.iter().take(5).map(|(d, i, j)| json!([w.name(*i as usize), w.name(*j as usize), r(*d)])).collect::<Vec<_>>(), "rest": rest.iter().map(|((i, j), d)| json!([i, j, d])).collect::<Vec<_>>(), "met": hits, "open": loose}))
}
