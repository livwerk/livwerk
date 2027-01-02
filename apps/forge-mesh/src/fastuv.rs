use crate::charts::adjacency;
use crate::unwrap::{positions, rebuild};
use crate::unwrap::{self, Opts};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

pub struct Done {
    pub mesh: Mesh,
    pub charts: usize,
    pub density: f32,
}

fn root(to: &mut [u32], mut x: u32) -> u32 {
    while to[x as usize] != x {
        to[x as usize] = to[to[x as usize] as usize];
        x = to[x as usize];
    }
    x
}

fn chart(pos: &[V3], tris: &[[u32; 3]], group: &[u16], most: usize) -> (Vec<u32>, usize) {
    let nt = tris.len();
    let mut adj = adjacency(pos, tris);
    for t in 0..nt {
        for k in 0..3 {
            let n = adj[t][k].0;
            if n != u32::MAX && group[n as usize] != group[t] {
                adj[t][k].0 = u32::MAX;
            }
        }
    }
    let raw: Vec<V3> = tris.iter().map(|t| { let p = t.map(|v| pos[v as usize]); mul(cross(sub(p[1], p[0]), sub(p[2], p[0])), 0.5) }).collect();
    let mut n: Vec<V3> = raw.iter().map(|x| norm(*x)).collect();
    let rounds = ((nt as f32).sqrt() * 0.06).clamp(4.0, 60.0) as usize;
    for _ in 0..rounds {
        let (now, a) = (&n, &adj);
        n = crate::par::rows(nt.div_ceil(8192) as u32, &|r| (r as usize * 8192..((r as usize + 1) * 8192).min(nt)).map(|t| {
            let s = a[t].iter().filter(|x| x.0 != u32::MAX).fold(mul(now[t], 1.2), |s, x| add(s, now[x.0 as usize]));
            norm_or(s, now[t])
        }).collect::<Vec<_>>()).into_iter().flatten().collect();
    }
    let axis = |v: V3| -> u8 { let k = (0..3).max_by(|a, b| v[*a].abs().total_cmp(&v[*b].abs())).unwrap_or(0); (k * 2 + (v[k] < 0.0) as usize) as u8 };
    let mut lab: Vec<u8> = n.iter().map(|v| axis(*v)).collect();
    for _ in 0..4 {
        for t in 0..nt {
            let l: Vec<u8> = adj[t].iter().filter(|x| x.0 != u32::MAX).map(|x| lab[x.0 as usize]).collect();
            if l.len() >= 2 && l[0] != lab[t] && l[1..].contains(&l[0]) {
                lab[t] = l[0];
            } else if l.len() == 3 && l[1] != lab[t] && l[1] == l[2] {
                lab[t] = l[1];
            }
        }
    }
    let mut of = vec![u32::MAX; nt];
    let (mut area, mut sum) = (Vec::new(), Vec::new());
    let mut stack = Vec::new();
    for s in 0..nt {
        if of[s] != u32::MAX {
            continue;
        }
        let id = area.len() as u32;
        let (mut a, mut c) = (0f32, [0f32; 3]);
        of[s] = id;
        stack.push(s as u32);
        while let Some(t) = stack.pop() {
            a += len(raw[t as usize]);
            c = add(c, raw[t as usize]);
            for (x, _) in adj[t as usize] {
                if x != u32::MAX && of[x as usize] == u32::MAX && lab[x as usize] == lab[t as usize] {
                    of[x as usize] = id;
                    stack.push(x);
                }
            }
        }
        area.push(a);
        sum.push(c);
    }
    let total: f32 = area.iter().sum();
    let mut to: Vec<u32> = (0..area.len() as u32).collect();
    let mut small = total * 0.0004;
    for round in 0..14 {
        let mut border: Vec<(u32, u32, f32)> = Vec::new();
        for t in 0..nt {
            let a = root(&mut to, of[t]);
            if area[a as usize] >= small {
                continue;
            }
            for (x, l) in adj[t] {
                if x != u32::MAX {
                    let b = root(&mut to, of[x as usize]);
                    if a != b {
                        border.push((a, b, l));
                    }
                }
            }
        }
        border.sort_unstable_by(|x, y| (x.0, x.1).cmp(&(y.0, y.1)));
        let mut best: Vec<(u32, u32, f32)> = Vec::new();
        let mut i = 0;
        while i < border.len() {
            let (mut j, mut l) = (i, 0.0);
            while j < border.len() && (border[j].0, border[j].1) == (border[i].0, border[i].1) {
                l += border[j].2;
                j += 1;
            }
            let (a, b) = (border[i].0, border[i].1);
            let w = l * (0.15 + dot(norm(sum[a as usize]), norm(sum[b as usize])).max(0.0));
            match best.last_mut() {
                Some(x) if x.0 == a => if w > x.2 { (x.1, x.2) = (b, w) },
                _ => best.push((a, b, w)),
            }
            i = j;
        }
        best.sort_by(|x, y| area[x.0 as usize].total_cmp(&area[y.0 as usize]));
        let mut any = false;
        for (a, b, _) in best {
            let (ra, rb) = (root(&mut to, a), root(&mut to, b));
            if ra != rb && area[ra as usize] < small {
                to[ra as usize] = rb;
                area[rb as usize] += area[ra as usize];
                sum[rb as usize] = add(sum[rb as usize], sum[ra as usize]);
                any = true;
            }
        }
        let left = (0..to.len()).filter(|i| to[*i] == *i as u32).count();
        if left <= most && !any {
            break;
        }
        if left > most && round > 2 {
            small *= 2.0;
        }
    }
    let mut map = vec![u32::MAX; to.len()];
    let mut k = 0;
    for x in &mut of {
        let r = root(&mut to, *x) as usize;
        if map[r] == u32::MAX {
            map[r] = k;
            k += 1;
        }
        *x = map[r];
    }
    (of, k as usize)
}

fn plane(w: V3) -> (V3, V3) {
    let u = if w[1].abs() > 0.9 { norm(cross(w, Z)) } else { norm(cross(Y, w)) };
    (u, cross(w, u))
}

fn unfold(pos: &[V3], tris: &[[u32; 3]], of: &mut [u32], mut n: usize) -> usize {
    let adj = adjacency(pos, tris);
    let nrm: Vec<V3> = tris.iter().map(|t| { let p = t.map(|v| pos[v as usize]); cross(sub(p[1], p[0]), sub(p[2], p[0])) }).collect();
    let all: f32 = nrm.iter().map(|x| len(*x)).sum();
    for _ in 0..4 {
        let mut list: Vec<Vec<u32>> = vec![Vec::new(); n];
        let mut sum = vec![[0f32; 3]; n];
        for (t, c) in of.iter().enumerate() {
            list[*c as usize].push(t as u32);
            sum[*c as usize] = add(sum[*c as usize], nrm[t]);
        }
        let hidden: Vec<bool> = {
            let parts = crate::par::rows(n as u32, &|c| {
                let l = &list[c as usize];
                let w = norm_or(sum[c as usize], Y);
                let (u, v) = plane(w);
                let area: f32 = l.iter().map(|t| len(nrm[*t as usize]) * 0.5).sum();
                let cell = (area / l.len().max(1) as f32).sqrt().max(1e-9) * 0.8;
                let q = |t: u32| tris[t as usize].map(|i| { let p = pos[i as usize]; [dot(p, u) / cell, dot(p, v) / cell, dot(p, w)] });
                let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
                l.iter().flat_map(|t| q(*t)).for_each(|p| (0..2).for_each(|k| { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]) }));
                let (gw, gh) = ((hi[0] - lo[0]) as usize + 2, (hi[1] - lo[1]) as usize + 2);
                if l.len() < 8 || gw * gh > 60_000_000 {
                    return Vec::new();
                }
                let mut top = vec![f32::MIN; gw * gh];
                for t in l {
                    let p = q(*t).map(|p| [p[0] - lo[0], p[1] - lo[1], p[2]]);
                    let a = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
                    if a <= 1e-9 {
                        continue;
                    }
                    let r = |k: usize| (p.iter().map(|x| x[k]).fold(f32::MAX, f32::min) as usize, p.iter().map(|x| x[k]).fold(0f32, f32::max) as usize);
                    let ((x0, x1), (y0, y1)) = (r(0), r(1));
                    for y in y0..=y1 {
                        for x in x0..=x1 {
                            let c = [x as f32 + 0.5, y as f32 + 0.5];
                            let s = ((c[0] - p[0][0]) * (p[2][1] - p[0][1]) - (c[1] - p[0][1]) * (p[2][0] - p[0][0])) / a;
                            let r = ((p[1][0] - p[0][0]) * (c[1] - p[0][1]) - (p[1][1] - p[0][1]) * (c[0] - p[0][0])) / a;
                            if s >= -0.2 && r >= -0.2 && s + r <= 1.2 {
                                let d = p[0][2] + (p[1][2] - p[0][2]) * s + (p[2][2] - p[0][2]) * r;
                                let e = &mut top[y * gw + x];
                                *e = e.max(d);
                            }
                        }
                    }
                }
                l.iter().filter(|t| {
                    let m = nrm[**t as usize];
                    if dot(m, w) <= 0.06 * len(m) {
                        return true;
                    }
                    let p = q(**t);
                    let c = [0, 1, 2].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0);
                    top[((c[1] - lo[1]) as usize) * gw + (c[0] - lo[0]) as usize] > c[2] + cell * 5.0
                }).copied().collect::<Vec<u32>>()
            });
            let mut h = vec![false; tris.len()];
            parts.into_iter().flatten().for_each(|t| h[t as usize] = true);
            h
        };
        let mut seen = vec![false; tris.len()];
        let (mut stack, mut made) = (Vec::new(), 0);
        for s in 0..tris.len() {
            if !hidden[s] || seen[s] {
                continue;
            }
            let (mut comp, mut a) = (Vec::new(), 0f32);
            seen[s] = true;
            stack.push(s as u32);
            while let Some(t) = stack.pop() {
                comp.push(t);
                a += len(nrm[t as usize]);
                for (x, _) in adj[t as usize] {
                    if x != u32::MAX && hidden[x as usize] && !seen[x as usize] && of[x as usize] == of[t as usize] {
                        seen[x as usize] = true;
                        stack.push(x);
                    }
                }
            }
            if a > all * 1.5e-5 && comp.len() > 3 {
                comp.iter().for_each(|t| of[*t as usize] = n as u32);
                n += 1;
                made += 1;
            }
        }
        if made == 0 || n > 3000 {
            break;
        }
    }
    let mut map = vec![u32::MAX; n];
    let mut k = 0;
    for x in of.iter_mut() {
        if map[*x as usize] == u32::MAX {
            map[*x as usize] = k;
            k += 1;
        }
        *x = map[*x as usize];
    }
    k as usize
}

fn flat(pos: &[V3], tris: &[[u32; 3]], of: &[u32], n: usize, size: u32, pad: u32) -> (Vec<[V2; 3]>, f32) {
    let mut sum = vec![[0f32; 3]; n];
    for (t, c) in tris.iter().zip(of) {
        let p = t.map(|v| pos[v as usize]);
        sum[*c as usize] = add(sum[*c as usize], cross(sub(p[1], p[0]), sub(p[2], p[0])));
    }
    let mut parts: Vec<(Vec<V2>, Vec<[u32; 3]>)> = vec![Default::default(); n];
    let mut ids: crate::vox::FastMap<u64, u32> = Default::default();
    let mut at = Vec::with_capacity(tris.len());
    for (t, c) in tris.iter().zip(of) {
        let w = norm_or(sum[*c as usize], Y);
        let (u, v) = plane(w);
        let p = &mut parts[*c as usize];
        let x = t.map(|i| *ids.entry((*c as u64) << 32 | i as u64).or_insert_with(|| {
            let q = pos[i as usize];
            p.0.push([dot(q, u), dot(q, v)]);
            p.0.len() as u32 - 1
        }));
        p.1.push(x);
        at.push((*c, x));
    }
    let input: Vec<(&[V2], &[[u32; 3]])> = parts.iter().map(|p| (p.0.as_slice(), p.1.as_slice())).collect();
    let k = crate::pack::pack(&input, size, pad);
    let r = size as f32;
    let uv = at.iter().map(|(c, x)| {
        let l = k.place[*c as usize];
        x.map(|i| { let q = parts[*c as usize].0[i as usize]; [((q[0] * l[0] - q[1] * l[1]) * l[4] + l[2]) / r, ((q[0] * l[1] + q[1] * l[0]) * l[4] + l[3]) / r] })
    }).collect();
    (uv, k.density)
}

pub const BIG: usize = 40_000;

pub fn atlas(m: &Mesh, by_mat: bool, size: u32, pad: u32, cone: f32) -> Done {
    let (orig, uv, charts, density) = spread(m, by_mat, size, pad, cone, BIG);
    Done { mesh: rebuild(m, &orig, &uv, false), charts, density }
}

pub fn corners(m: &Mesh, by_mat: bool, size: u32, pad: u32, cone: f32) -> (Vec<u32>, Vec<[V2; 3]>) {
    let (orig, uv, ..) = spread(m, by_mat, size, pad, cone, BIG / 10);
    (orig, uv)
}

fn spread(m: &Mesh, by_mat: bool, size: u32, pad: u32, cone: f32, big: usize) -> (Vec<u32>, Vec<[V2; 3]>, usize, f32) {
    let (pos, tris, orig) = positions(m, by_mat);
    if tris.len() < big {
        let u = unwrap::unwrap(&pos, &tris, &Opts { mat: "", cone_deg: cone, min_tris: 16, size, pad, crease_deg: 50.0, relax: 6 });
        if u.density > 0.0 && u.charts < 4000 {
            return (orig, u.corner_uv, u.charts, u.density);
        }
    }
    let group: Vec<u16> = orig.iter().map(|t| if by_mat { m.tri_mat[*t as usize] } else { 0 }).collect();
    let (mut most, mut pad) = (500, pad);
    loop {
        let (mut of, n) = chart(&pos, &tris, &group, most);
        let n = unfold(&pos, &tris, &mut of, n);
        let (uv, density) = flat(&pos, &tris, &of, n, size, pad);
        if density > 0.0 || most < 20 {
            return (orig, uv, n, density);
        }
        (most, pad) = (most / 3, (pad / 2).max(1));
    }
}
