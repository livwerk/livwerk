use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

pub struct Charts {
    pub of: Vec<u32>,
    pub n: usize,
}

struct Item {
    cost: f32,
    tri: u32,
}
impl PartialEq for Item {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost).then(o.tri.cmp(&self.tri))
    }
}

pub fn adjacency(pos: &[V3], tris: &[[u32; 3]]) -> Vec<[(u32, f32); 3]> {
    let mut edges: Vec<(u32, u32, u32, u8)> = Vec::with_capacity(tris.len() * 3);
    for (t, tri) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            if a != b {
                edges.push((a.min(b), a.max(b), t as u32, k as u8));
            }
        }
    }
    edges.sort_unstable();
    let mut out = vec![[(u32::MAX, 0f32); 3]; tris.len()];
    let mut i = 0;
    while i < edges.len() {
        let mut j = i + 1;
        while j < edges.len() && edges[j].0 == edges[i].0 && edges[j].1 == edges[i].1 {
            j += 1;
        }
        if j - i == 2 {
            let l = dist(pos[edges[i].0 as usize], pos[edges[i].1 as usize]);
            out[edges[i].2 as usize][edges[i].3 as usize] = (edges[i + 1].2, l);
            out[edges[i + 1].2 as usize][edges[i + 1].3 as usize] = (edges[i].2, l);
        }
        i = j;
    }
    out
}

pub fn grow(pos: &[V3], tris: &[[u32; 3]], cone_deg: f32, min_tris: usize) -> Charts {
    let nt = tris.len();
    let adj = adjacency(pos, tris);
    let fn_area: Vec<V3> = tris.iter().map(|t| mul(cross(sub(pos[t[1] as usize], pos[t[0] as usize]), sub(pos[t[2] as usize], pos[t[0] as usize])), 0.5)).collect();
    let unit: Vec<V3> = fn_area.iter().map(|n| norm(*n)).collect();
    let limit = fm::cosf(rad(cone_deg.clamp(5.0, 89.0)));
    let mut of = vec![u32::MAX; nt];
    let mut seeds: Vec<u32> = (0..nt as u32).collect();
    seeds.sort_by(|a, b| len(fn_area[*b as usize]).total_cmp(&len(fn_area[*a as usize])).then(a.cmp(b)));
    let mut sums: Vec<V3> = Vec::new();
    for &seed in &seeds {
        if of[seed as usize] != u32::MAX || len(fn_area[seed as usize]) <= 0.0 {
            continue;
        }
        let c = sums.len() as u32;
        let mut sum = fn_area[seed as usize];
        of[seed as usize] = c;
        let mut heap = BinaryHeap::new();
        let push = |heap: &mut BinaryHeap<Item>, of: &[u32], t: u32, sum: V3| {
            for (n, _) in adj[t as usize] {
                if n != u32::MAX && of[n as usize] == u32::MAX {
                    heap.push(Item { cost: 1.0 - dot(unit[n as usize], norm(sum)), tri: n });
                }
            }
        };
        push(&mut heap, &of, seed, sum);
        while let Some(it) = heap.pop() {
            let t = it.tri as usize;
            if of[t] != u32::MAX {
                continue;
            }
            let now = 1.0 - dot(unit[t], norm(sum));
            if now > it.cost + 0.02 {
                heap.push(Item { cost: now, tri: it.tri });
                continue;
            }
            if 1.0 - now < limit {
                continue;
            }
            of[t] = c;
            sum = add(sum, fn_area[t]);
            push(&mut heap, &of, it.tri, sum);
        }
        sums.push(sum);
    }
    for t in 0..nt {
        if of[t] == u32::MAX {
            let near = adj[t].iter().find(|(n, _)| *n != u32::MAX && of[*n as usize] != u32::MAX).map(|(n, _)| of[*n as usize]);
            of[t] = near.unwrap_or_else(|| {
                sums.push([0.0; 3]);
                sums.len() as u32 - 1
            });
        }
    }
    let relaxed = fm::cosf(rad((cone_deg + 10.0).clamp(5.0, 89.0)));
    for _ in 0..4 {
        let mut moved = 0;
        for t in 0..nt {
            let c = of[t];
            let near: Vec<u32> = adj[t].iter().filter(|(n, _)| *n != u32::MAX).map(|(n, _)| of[*n as usize]).collect();
            for &other in &near {
                if other != c && near.iter().filter(|x| **x == other).count() >= 2 && dot(unit[t], norm(sums[other as usize])) >= relaxed {
                    of[t] = other;
                    sums[c as usize] = sub(sums[c as usize], fn_area[t]);
                    sums[other as usize] = add(sums[other as usize], fn_area[t]);
                    moved += 1;
                    break;
                }
            }
        }
        if moved == 0 {
            break;
        }
    }
    let mut label = vec![u32::MAX; nt];
    let mut sums: Vec<V3> = Vec::new();
    let mut count: Vec<usize> = Vec::new();
    let mut stack: Vec<u32> = Vec::new();
    for s in 0..nt {
        if label[s] != u32::MAX {
            continue;
        }
        let id = sums.len() as u32;
        let (mut sum, mut cnt) = ([0f32; 3], 0usize);
        label[s] = id;
        stack.push(s as u32);
        while let Some(t) = stack.pop() {
            sum = add(sum, fn_area[t as usize]);
            cnt += 1;
            for (n, _) in adj[t as usize] {
                if n != u32::MAX && label[n as usize] == u32::MAX && of[n as usize] == of[t as usize] {
                    label[n as usize] = id;
                    stack.push(n);
                }
            }
        }
        sums.push(sum);
        count.push(cnt);
    }
    let mut of = label;
    for _ in 0..8 {
        let mut border: Vec<(u32, u32, f32)> = Vec::new();
        for t in 0..nt {
            for (n, l) in adj[t] {
                if n != u32::MAX && of[n as usize] != of[t] && count[of[t] as usize] < min_tris {
                    border.push((of[t], of[n as usize], l));
                }
            }
        }
        if border.is_empty() {
            break;
        }
        border.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
        let mut target = vec![u32::MAX; sums.len()];
        let mut i = 0;
        let mut best: (u32, f32) = (u32::MAX, 0.0);
        while i < border.len() {
            let (a, b) = (border[i].0, border[i].1);
            let mut l = 0.0;
            let mut j = i;
            while j < border.len() && border[j].0 == a && border[j].1 == b {
                l += border[j].2;
                j += 1;
            }
            if dot(norm(sums[a as usize]), norm(sums[b as usize])) > -0.5 && l > best.1 {
                best = (b, l);
            }
            if j == border.len() || border[j].0 != a {
                target[a as usize] = best.0;
                best = (u32::MAX, 0.0);
            }
            i = j;
        }
        let mut to: Vec<u32> = (0..sums.len() as u32).collect();
        let root = |to: &[u32], mut x: u32| {
            while to[x as usize] != x {
                x = to[x as usize];
            }
            x
        };
        let mut merged = false;
        for a in 0..sums.len() {
            if target[a] == u32::MAX {
                continue;
            }
            let (ra, rb) = (root(&to, a as u32), root(&to, target[a]));
            if ra == rb {
                continue;
            }
            to[ra as usize] = rb;
            sums[rb as usize] = add(sums[rb as usize], sums[ra as usize]);
            count[rb as usize] += count[ra as usize];
            count[ra as usize] = 0;
            merged = true;
        }
        if !merged {
            break;
        }
        for c in &mut of {
            *c = root(&to, *c);
        }
    }
    let mut map = vec![u32::MAX; sums.len()];
    let mut n = 0u32;
    for c in &mut of {
        if map[*c as usize] == u32::MAX {
            map[*c as usize] = n;
            n += 1;
        }
        *c = map[*c as usize];
    }
    Charts { of, n: n as usize }
}
