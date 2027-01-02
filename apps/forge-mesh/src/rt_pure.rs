use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::{HashMap, VecDeque};

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

fn ang(a: V3, b: V3, c: V3) -> f32 {
    let (u, v) = (norm_or(sub(a, b), X), norm_or(sub(c, b), Y));
    fm::acosf(dot(u, v).clamp(-1.0, 1.0)).to_degrees()
}

fn badness(q: [u32; 4], pos: &[V3]) -> f32 {
    let p = q.map(|v| pos[v as usize]);
    (0..4).map(|i| (ang(p[(i + 3) % 4], p[i], p[(i + 1) % 4]) - 90.0).abs()).fold(0f32, f32::max)
}

pub fn split_big(polys: &mut Vec<Vec<u32>>, pos: &[V3]) {
    let mut edges: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
    for f in polys.iter() {
        for i in 0..f.len() {
            edges.insert(key(f[i], f[(i + 1) % f.len()]));
        }
    }
    let mut out = Vec::with_capacity(polys.len());
    for mut f in polys.drain(..) {
        while f.len() > 4 {
            let n = f.len();
            let best = (0..n)
                .filter(|i| !edges.contains(&key(f[*i], f[(*i + 3) % n])))
                .map(|i| (badness([f[i], f[(i + 1) % n], f[(i + 2) % n], f[(i + 3) % n]], pos), i))
                .min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
            let Some((_, i)) = best else { break };
            out.push(vec![f[i], f[(i + 1) % n], f[(i + 2) % n], f[(i + 3) % n]]);
            edges.insert(key(f[i], f[(i + 3) % n]));
            let (a, b) = ((i + 1) % n, (i + 2) % n);
            let (hi, lo) = (a.max(b), a.min(b));
            f.remove(hi);
            f.remove(lo);
        }
        out.push(f);
    }
    *polys = out;
}

struct Faces {
    f: Vec<Option<Vec<u32>>>,
    edge: HashMap<(u32, u32), Vec<u32>>,
}

impl Faces {
    fn add(&mut self, v: Vec<u32>) -> u32 {
        let id = self.f.len() as u32;
        for i in 0..v.len() {
            self.edge.entry(key(v[i], v[(i + 1) % v.len()])).or_default().push(id);
        }
        self.f.push(Some(v));
        id
    }
    fn remove(&mut self, id: u32) {
        if let Some(v) = self.f[id as usize].take() {
            for i in 0..v.len() {
                if let Some(l) = self.edge.get_mut(&key(v[i], v[(i + 1) % v.len()])) {
                    l.retain(|x| *x != id);
                }
            }
        }
    }
    fn across(&self, id: u32, a: u32, b: u32) -> Option<u32> {
        self.edge.get(&key(a, b)).and_then(|l| (l.len() == 2).then(|| if l[0] == id { l[1] } else { l[0] }))
    }
    fn get(&self, id: u32) -> &[u32] {
        self.f[id as usize].as_deref().unwrap_or(&[])
    }
}

fn shared(a: &[u32], b: &[u32]) -> Option<(u32, u32)> {
    (0..a.len()).map(|i| (a[i], a[(i + 1) % a.len()])).find(|(x, y)| b.contains(x) && b.contains(y))
}

pub fn pair_far(polys: &mut Vec<Vec<u32>>, pos: &[V3], max_path: usize) -> usize {
    let mut fs = Faces { f: Vec::new(), edge: HashMap::new() };
    for p in polys.drain(..) {
        fs.add(p);
    }
    let limit = fs.f.len() * 4 + 64;
    let mut t = 0u32;
    while (t as usize) < fs.f.len() && fs.f.len() < limit {
        if fs.get(t).len() != 3 {
            t += 1;
            continue;
        }
        let mut prev: HashMap<u32, u32> = HashMap::new();
        let mut queue = VecDeque::from([(t, 0usize)]);
        prev.insert(t, t);
        let mut goal = None;
        while let Some((f, d)) = queue.pop_front() {
            if f != t && fs.get(f).len() == 3 {
                goal = Some(f);
                break;
            }
            if d >= max_path || (f != t && fs.get(f).len() != 4) {
                continue;
            }
            let v = fs.get(f).to_vec();
            for i in 0..v.len() {
                if let Some(g) = fs.across(f, v[i], v[(i + 1) % v.len()]) {
                    if !prev.contains_key(&g) && matches!(fs.get(g).len(), 3 | 4) {
                        prev.insert(g, f);
                        queue.push_back((g, d + 1));
                    }
                }
            }
        }
        let Some(goal) = goal else {
            t += 1;
            continue;
        };
        let mut path = vec![goal];
        while *path.last().unwrap() != t {
            path.push(prev[path.last().unwrap()]);
        }
        path.reverse();
        let mut cur = t;
        let mut ok = true;
        for w in 1..path.len() {
            let next = path[w];
            let (tv, nv) = (fs.get(cur).to_vec(), fs.get(next).to_vec());
            if nv.len() == 3 {
                let Some((a, b)) = shared(&tv, &nv) else { ok = false; break };
                let x = *tv.iter().find(|v| **v != a && **v != b).unwrap();
                let y = *nv.iter().find(|v| **v != a && **v != b).unwrap();
                if x == y {
                    ok = false;
                    break;
                }
                fs.remove(cur);
                fs.remove(next);
                fs.add(vec![a, y, b, x]);
                break;
            }
            let Some((a, b)) = shared(&tv, &nv) else { ok = false; break };
            let x = *tv.iter().find(|v| **v != a && **v != b).unwrap();
            let k = nv.iter().position(|v| *v == b).unwrap();
            let (y, z) = (nv[(k + 2) % 4], nv[(k + 3) % 4]);
            let p = [b, x, a, y, z];
            let mut uniq = p.to_vec();
            uniq.sort_unstable();
            uniq.dedup();
            if uniq.len() != 5 {
                ok = false;
                break;
            }
            let after = path[w + 1];
            let av = fs.get(after).to_vec();
            let Some(j) = (0..5).find(|j| av.contains(&p[*j]) && av.contains(&p[(*j + 1) % 5])) else { ok = false; break };
            let c1 = ([p[(j + 4) % 5], p[j], p[(j + 1) % 5]], [p[(j + 1) % 5], p[(j + 2) % 5], p[(j + 3) % 5], p[(j + 4) % 5]]);
            let c2 = ([p[j], p[(j + 1) % 5], p[(j + 2) % 5]], [p[(j + 2) % 5], p[(j + 3) % 5], p[(j + 4) % 5], p[j]]);
            let taken = |t: [u32; 3]| fs.edge.get(&key(t[0], t[2])).is_some_and(|l| !l.is_empty());
            let (tri, quad) = match (taken(c1.0), taken(c2.0)) {
                (false, false) => if badness(c1.1, pos) <= badness(c2.1, pos) { c1 } else { c2 },
                (false, true) => c1,
                (true, false) => c2,
                (true, true) => {
                    ok = false;
                    break;
                }
            };
            fs.remove(cur);
            fs.remove(next);
            fs.add(quad.to_vec());
            cur = fs.add(tri.to_vec());
        }
        let _ = ok;
        t += 1;
    }
    let left = fs.f.iter().flatten().filter(|v| v.len() == 3).count();
    *polys = fs.f.into_iter().flatten().collect();
    left
}
