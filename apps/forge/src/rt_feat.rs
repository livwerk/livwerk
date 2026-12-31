use crate::rig::Rig;
use crate::rt_field::Cons;
use crate::rt_thin;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub struct Feat {
    pub cons: Vec<Cons>,
    pub segs: Vec<[V3; 2]>,
    pub corners: usize,
    pub kinds: [usize; 3],
    pub ctype: Vec<u8>,
    pub raw: Vec<[V3; 2]>,
    pub crease_verts: usize,
}

fn find(uf: &mut [u32], mut a: u32) -> u32 {
    while uf[a as usize] != a {
        uf[a as usize] = uf[uf[a as usize] as usize];
        a = uf[a as usize];
    }
    a
}

fn smooth_normals(pos: &[V3], tris: &[[u32; 3]], e: &[(u32, u32, u32)], cos_lim: f32, iters: u32) -> Vec<V3> {
    let raw: Vec<(V3, f32)> = tris
        .iter()
        .map(|t| {
            let p = t.map(|v| pos[v as usize]);
            let c = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            (norm_or(c, Y), len(c) * 0.5)
        })
        .collect();
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); tris.len()];
    let mut i = 0;
    while i < e.len() {
        let mut j = i;
        while j < e.len() && e[j].0 == e[i].0 && e[j].1 == e[i].1 {
            j += 1;
        }
        if j - i == 2 {
            adj[e[i].2 as usize].push(e[i + 1].2);
            adj[e[i + 1].2 as usize].push(e[i].2);
        }
        i = j;
    }
    let mut n: Vec<V3> = raw.iter().map(|r| r.0).collect();
    for _ in 0..iters {
        n = (0..tris.len())
            .map(|t| {
                let mut s = mul(n[t], raw[t].1);
                for &u in &adj[t] {
                    if dot(n[t], n[u as usize]) >= cos_lim {
                        s = madd(s, n[u as usize], raw[u as usize].1);
                    }
                }
                norm_or(s, n[t])
            })
            .collect();
    }
    n
}

pub(crate) fn along(v: u32, first: u32, nb: &[Vec<u32>], pos: &[V3], span: f32, stop: &[bool]) -> V3 {
    let (mut prev, mut cur, mut walked) = (v, first, dist(pos[v as usize], pos[first as usize]));
    while walked < span && nb[cur as usize].len() == 2 && !stop[cur as usize] {
        let next = if nb[cur as usize][0] == prev { nb[cur as usize][1] } else { nb[cur as usize][0] };
        if next == v {
            break;
        }
        walked += dist(pos[cur as usize], pos[next as usize]);
        (prev, cur) = (cur, next);
    }
    pos[cur as usize]
}

pub fn creases(pos: &[V3], tris: &[[u32; 3]], tri_mat: &[u16], sharp: f32, mats: bool, s: f32) -> Feat {
    let (min_len, span) = (3.0 * s, s);
    let n = pos.len();
    let mut e: Vec<(u32, u32, u32)> = Vec::with_capacity(tris.len() * 3);
    for (t, tri) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            if a != b {
                e.push((a.min(b), a.max(b), t as u32));
            }
        }
    }
    e.sort_unstable();
    let cos_lim = fm::cosf(rad(sharp.clamp(0.0, 180.0)));
    let sm = if sharp > 0.0 { smooth_normals(pos, tris, &e, cos_lim, 3) } else { Vec::new() };
    let mut feat: Vec<(u32, u32, bool, f32)> = Vec::new();
    let mut i = 0;
    while i < e.len() {
        let mut j = i;
        while j < e.len() && e[j].0 == e[i].0 && e[j].1 == e[i].1 {
            j += 1;
        }
        let w = match j - i {
            2 => {
                let (t0, t1) = (e[i].2 as usize, e[i + 1].2 as usize);
                if mats && tri_mat[t0] != tri_mat[t1] {
                    Some(-2.0)
                } else {
                    (sharp > 0.0 && dot(sm[t0], sm[t1]) < cos_lim).then(|| dot(sm[t0], sm[t1]))
                }
            }
            _ => Some(-3.0),
        };
        if let Some(w) = w {
            feat.push((e[i].0, e[i].1, j - i != 2, w));
        }
        i = j;
    }
    let raw: Vec<[V3; 2]> = feat.iter().map(|f| [pos[f.0 as usize], pos[f.1 as usize]]).collect();
    let mut vn = vec![[0f32; 3]; n];
    for t in tris {
        let c = cross(sub(pos[t[1] as usize], pos[t[0] as usize]), sub(pos[t[2] as usize], pos[t[0] as usize]));
        for v in t {
            vn[*v as usize] = add(vn[*v as usize], c);
        }
    }
    let vn: Vec<V3> = vn.into_iter().map(|v| norm_or(v, Y)).collect();
    rt_thin::thin(&mut feat, pos, tris, 1.5 * s);
    rt_thin::crowd(&mut feat, pos, &vn, 0.75 * s);
    rt_thin::thin(&mut feat, pos, tris, 1.5 * s);
    let mut uf: Vec<u32> = (0..n as u32).collect();
    for (a, b) in feat.iter().map(|f| (f.0, f.1)).chain(rt_thin::bridges(&feat, pos, 1.5 * s)) {
        let (a, b) = (find(&mut uf, a), find(&mut uf, b));
        if a != b {
            uf[a.max(b) as usize] = a.min(b);
        }
    }
    let mut chain = vec![0f32; n];
    for f in &feat {
        let r = find(&mut uf, f.0);
        chain[r as usize] += dist(pos[f.0 as usize], pos[f.1 as usize]);
    }
    feat.retain(|f| f.2 || chain[find(&mut uf, f.0) as usize] >= min_len);
    let mut nb: Vec<Vec<u32>> = vec![Vec::new(); n];
    for f in &feat {
        nb[f.0 as usize].push(f.1);
        nb[f.1 as usize].push(f.0);
    }
    let mut cons = vec![Cons::default(); n];
    let mut open = vec![false; n];
    for f in feat.iter().filter(|f| f.2) {
        open[f.0 as usize] = true;
        open[f.1 as usize] = true;
    }
    let none = vec![false; n];
    let mut corner_at: Vec<V3> = Vec::new();
    let mut turn: Vec<(f32, u32)> = Vec::new();
    let mut fork: Vec<(usize, u32)> = Vec::new();
    let mut kinds = [0usize; 3];
    let mut ctype = vec![0u8; n];
    for v in 0..n {
        let p = pos[v];
        match nb[v].len() {
            0 => {}
            2 => {
                let (a, b) = (along(v as u32, nb[v][0], &nb, pos, span, &none), along(v as u32, nb[v][1], &nb, pos, span, &none));
                let (da, db) = (norm_or(sub(a, p), X), norm_or(sub(b, p), X));
                if dot(da, db) > -0.7071 {
                    turn.push((dot(da, db), v as u32));
                }
            }
            1 => {
                kinds[0] += 1;
                ctype[v] = 1;
            }
            k => fork.push((k, v as u32)),
        }
    }
    fork.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
    turn.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
    let cand = fork.iter().map(|f| (2u8, f.1)).chain(turn.iter().map(|t| (3u8, t.1)));
    for (ty, v) in cand {
        let p = pos[v as usize];
        if corner_at.iter().all(|c| dist(*c, p) >= span) {
            cons[v as usize] = Cons { kind: 2, at: p, ..Cons::default() };
            corner_at.push(p);
            kinds[ty as usize - 1] += 1;
            ctype[v as usize] = ty;
        }
    }
    let stop: Vec<bool> = cons.iter().map(|c| c.kind == 2).collect();
    for v in 0..n {
        let k = nb[v].len();
        if stop[v] || !(k == 1 || k == 2) {
            continue;
        }
        let p = pos[v];
        let a = along(v as u32, nb[v][0], &nb, pos, span, &stop);
        let b = if k == 2 { along(v as u32, nb[v][1], &nb, pos, span, &stop) } else { p };
        cons[v] = Cons { kind: 1, dir: norm_or(sub(a, b), X), at: p, ..Cons::default() };
    }
    let corners = cons.iter().filter(|c| c.kind == 2).count();
    let creased = cons.iter().filter(|c| c.kind == 1).count();
    for v in 0..n {
        cons[v].open = open[v];
    }
    Feat { cons, segs: feat.iter().map(|f| [pos[f.0 as usize], pos[f.1 as usize]]).collect(), corners, kinds, ctype, raw, crease_verts: creased }
}

pub fn bones(pos: &[V3], nrm: &[V3], rig: &Rig, skin: Option<(&[[u16; 4]], &[[f32; 4]])>, strength: f32, cons: &mut [Cons]) {
    let rest = rig.rest_world();
    let seg: Vec<(V3, V3)> = rig.bones.iter().enumerate().map(|(b, bone)| (rest[b].t, bone.tail)).collect();
    let axis: Vec<V3> = seg.iter().map(|(h, t)| norm_or(sub(*t, *h), [0.0; 3])).collect();
    let segd = |p: V3, b: usize| {
        let (a, t) = seg[b];
        let ab = sub(t, a);
        let k = if dot(ab, ab) > 1e-20 { (dot(sub(p, a), ab) / dot(ab, ab)).clamp(0.0, 1.0) } else { 0.0 };
        dist(p, madd(a, ab, k))
    };
    for v in 0..pos.len() {
        let mut mix: Vec<(usize, f32)> = Vec::new();
        if let Some((j, w)) = skin {
            for k in 0..4 {
                if w[v][k] > 0.0 && (j[v][k] as usize) < axis.len() {
                    mix.push((j[v][k] as usize, w[v][k]));
                }
            }
        } else {
            let mut d: Vec<(f32, usize)> = (0..seg.len()).filter(|b| dot(axis[*b], axis[*b]) > 0.0).map(|b| (segd(pos[v], b), b)).collect();
            d.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
            let eps = d.first().map(|x| x.0 * 0.05 + 1e-4).unwrap_or(1.0);
            for &(dd, b) in d.iter().take(2) {
                let w = 1.0 / (dd + eps);
                mix.push((b, w * w * w * w));
            }
        }
        mix.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
        let n = nrm[v];
        let (mut sum, mut ws) = ([0f32; 3], 0f32);
        for &(b, w) in &mix {
            let t = sub(axis[b], mul(n, dot(n, axis[b])));
            let k = len(t);
            if k < 0.2 {
                continue;
            }
            let t = mul(t, 1.0 / k);
            let w = w * k;
            if ws == 0.0 {
                sum = t;
            } else {
                let (a, b) = rt_field_compat(sum, n, t);
                sum = norm_or(add(mul(a, ws), mul(b, w)), sum);
            }
            ws += w;
        }
        let total: f32 = mix.iter().map(|x| x.1).sum();
        if cons[v].kind == 0 && ws > 0.0 && total > 0.0 {
            cons[v].soft = sum;
            cons[v].sw = strength * ws / total;
        }
    }
}

fn rt_field_compat(a: V3, n: V3, b: V3) -> (V3, V3) {
    crate::rt_field::compat_o(a, n, b, n)
}

pub struct Segs {
    h: f32,
    cells: HashMap<[i32; 3], Vec<u32>>,
    segs: Vec<[V3; 2]>,
}

fn on_seg(p: V3, s: &[V3; 2]) -> V3 {
    let ab = sub(s[1], s[0]);
    let k = if dot(ab, ab) > 1e-30 { (dot(sub(p, s[0]), ab) / dot(ab, ab)).clamp(0.0, 1.0) } else { 0.0 };
    madd(s[0], ab, k)
}

impl Segs {
    pub fn new(segs: &[[V3; 2]], h: f32) -> Segs {
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        let cell = |p: V3| [0, 1, 2].map(|k| fm::floorf(p[k] / h) as i32);
        for (i, s) in segs.iter().enumerate() {
            let (a, b) = (cell(vmin(s[0], s[1])), cell(vmax(s[0], s[1])));
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        cells.entry([x, y, z]).or_default().push(i as u32);
                    }
                }
            }
        }
        Segs { h, cells, segs: segs.to_vec() }
    }
    pub fn is_empty(&self) -> bool {
        self.segs.is_empty()
    }
    pub fn nearest(&self, p: V3, reach: f32) -> Option<(V3, f32)> {
        let r = (reach / self.h).ceil() as i32;
        let c = [0, 1, 2].map(|k| fm::floorf(p[k] / self.h) as i32);
        let mut best: Option<(V3, f32)> = None;
        for x in c[0] - r..=c[0] + r {
            for y in c[1] - r..=c[1] + r {
                for z in c[2] - r..=c[2] + r {
                    for &i in self.cells.get(&[x, y, z]).map(|v| v.as_slice()).unwrap_or(&[]) {
                        let q = on_seg(p, &self.segs[i as usize]);
                        let d = dist(p, q);
                        if d <= reach && best.is_none_or(|b| d < b.1) {
                            best = Some((q, d));
                        }
                    }
                }
            }
        }
        best
    }
}
