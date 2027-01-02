use crate::space::{World, heads};
use crate::stage::Stage;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, HashSet};

pub fn flood(next: &[Vec<u32>], seen: &mut [bool], start: impl Iterator<Item = usize>) -> Vec<u32> {
    let mut all: Vec<u32> = start.map(|i| i as u32).collect();
    all.iter().for_each(|i| seen[*i as usize] = true);
    let mut k = 0;
    while k < all.len() {
        for j in &next[all[k] as usize] {
            if !std::mem::replace(&mut seen[*j as usize], true) {
                all.push(*j);
            }
        }
        k += 1;
    }
    all
}

pub fn crews(w: &World, st: &Stage) -> Vec<Vec<[u32; 2]>> {
    let all: HashSet<&str> = st.crews.iter().map(String::as_str).collect();
    let mut ids: BTreeMap<&str, u32> = BTreeMap::new();
    w.names.iter().map(|n| heads(n).zip(heads(n).skip(1)).filter(|(_, up)| all.contains(up)).map(|(own, up)| [up, own].map(|s| { let k = ids.len() as u32; *ids.entry(s).or_insert(k) })).collect()).collect()
}

const PLAY: f32 = 0.002;

pub fn parted(w: &World, crews: &[Vec<[u32; 2]>], a: u32, b: u32) -> Option<(u32, u32)> {
    let [x, y] = [a, b].map(|i| &crews[w.nodes[i as usize].name as usize]);
    x.iter().find_map(|p| y.iter().find(|q| q[0] == p[0] && q[1] != p[1]).map(|q| (p[1].min(q[1]), p[1].max(q[1]))))
}

pub fn held(w: &World, st: &Stage, crews: &[Vec<[u32; 2]>], ground: &[bool], next: &mut [Vec<u32>]) -> Vec<bool> {
    let standing = |next: &[Vec<u32>]| {
        let mut seen = vec![false; next.len()];
        flood(next, &mut seen, (0..next.len()).filter(|i| ground[*i]));
        seen
    };
    let mut held = standing(next);
    if !st.crews.is_empty() {
        for i in (0..w.nodes.len()).filter(|i| !held[*i] && !crews[w.nodes[*i].name as usize].is_empty()) {
            let p = &w.nodes[i].put;
            let mut on = Vec::new();
            w.near(sub(p.lo, [PLAY; 3]), add(p.hi, [PLAY; 3]), |j| if parted(w, &crews, i as u32, j).is_some() && crate::gap::gap(p, &w.nodes[j as usize].put, PLAY).is_some() { on.push(j) });
            for j in on {
                next[i].push(j);
                next[j as usize].push(i as u32);
            }
        }
        held = standing(next);
    }
    held
}
