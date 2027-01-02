use crate::trim::{Mark, Work};
use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::HashMap;

pub struct Hem {
    pub round: f32,
    pub deep: f32,
    pub lip: f32,
    pub duct: Option<Duct>,
}

pub struct Duct {
    pub to: Vec<V3>,
    pub scale: f32,
}

#[derive(Clone, Copy)]
struct Post {
    v: u32,
    o: V3,
    round: f32,
    deep: f32,
    lip: f32,
}

type Row = Vec<(V3, V3)>;

pub fn border(w: &mut Work, cut: usize) {
    let mut open: HashMap<(u32, u32), ()> = HashMap::new();
    for t in &w.tris {
        for k in 0..3 {
            let e = (t[k], t[(k + 1) % 3]);
            if open.remove(&(e.1, e.0)).is_none() {
                open.insert(e, ());
            }
        }
    }
    let mut l: Vec<(u32, u32)> = open.into_keys().filter(|e| !w.marks.contains_key(e)).collect();
    l.sort_unstable();
    let way = |e: &(u32, u32)| norm_or(sub(w.p[e.1 as usize], w.p[e.0 as usize]), X);
    let into: HashMap<u32, V3> = l.iter().map(|e| (e.1, way(e))).collect();
    let from: HashMap<u32, V3> = l.iter().map(|e| (e.0, way(e))).collect();
    let mild = |own: V3, o: Option<&V3>| o.filter(|o| dot(**o, own) > 0.9).map_or(own, |o| norm(add(own, *o)));
    let more: Vec<((u32, u32), Mark)> = l.iter().map(|e| { let own = way(e); (*e, Mark { cut, t: [mild(own, into.get(&e.0)), mild(own, from.get(&e.1))] }) }).collect();
    w.marks.extend(more);
}

fn chains(w: &Work) -> Vec<(Vec<((u32, u32), Mark)>, bool)> {
    let mut l: Vec<((u32, u32), Mark)> = w.marks.iter().map(|(e, m)| (*e, *m)).collect();
    l.sort_by_key(|e| e.0);
    let from: HashMap<u32, usize> = l.iter().enumerate().map(|(i, e)| (e.0.0, i)).collect();
    let into: HashMap<u32, usize> = l.iter().enumerate().map(|(i, e)| (e.0.1, i)).collect();
    let mut used = vec![false; l.len()];
    let mut out = Vec::new();
    let heads: Vec<usize> = (0..l.len()).filter(|i| !into.contains_key(&l[*i].0.0)).collect();
    let near = |v: u32| from.get(&v).copied().or_else(|| heads.iter().copied().map(|i| (dist(w.p[l[i].0.0 as usize], w.p[v as usize]), i)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 < 5e-5).map(|x| x.1));
    let lone = heads.iter().copied().filter(|i| !l.iter().any(|e| !from.contains_key(&e.0.1) && dist(w.p[e.0.1 as usize], w.p[l[*i].0.0 as usize]) < 5e-5));
    for s in lone.chain(0..l.len()) {
        if used[s] {
            continue;
        }
        let (mut c, mut at) = (Vec::new(), Some(s));
        while let Some(i) = at.filter(|i| !used[*i]) {
            used[i] = true;
            c.push(l[i]);
            at = near(l[i].0.1);
        }
        let shut = c.len() > 2 && at == Some(s);
        out.push((c, shut));
    }
    out
}

fn posts(w: &Work, c: &[((u32, u32), Mark)], shut: bool, hems: &[Hem]) -> Vec<Post> {
    let side = |t: V3, v: u32| norm_or(cross(t, w.n[v as usize]), X);
    let one = |v: u32, t: V3, cut: usize| Post { v, o: side(t, v), round: hems[cut].round, deep: hems[cut].deep, lip: hems[cut].lip };
    let mix = |p: &Post, q: &Post, o: V3, t: f32| { let f = |a: f32, b: f32| a + (b - a) * t; Post { v: p.v, o, round: f(p.round, q.round), deep: f(p.deep, q.deep), lip: f(p.lip, q.lip) } };
    let mut out: Vec<Post> = Vec::new();
    let n = c.len();
    for k in 0..n + (!shut) as usize {
        let before = if k > 0 { Some(&c[k - 1]) } else if shut { Some(&c[n - 1]) } else { None };
        let after = c.get(k);
        let v = after.map_or_else(|| c[n - 1].0.1, |e| e.0.0);
        let (Some(a), Some(b)) = (before, after) else {
            let (t, cut) = before.map(|e| (e.1.t[1], e.1.cut)).or(after.map(|e| (e.1.t[0], e.1.cut))).unwrap_or((X, 0));
            out.push(one(v, t, cut));
            continue;
        };
        let (p, q) = (one(v, a.1.t[1], a.1.cut), one(v, b.1.t[0], b.1.cut));
        let cos = dot(p.o, q.o);
        if cos > 0.92 && a.1.cut == b.1.cut {
            out.push(Post { o: norm_or(add(p.o, q.o), p.o), ..p });
            continue;
        }
        let bend = dot(cross(a.1.t[1], b.1.t[0]), w.n[v as usize]);
        if bend < 0.0 {
            let o = norm_or(add(p.o, q.o), p.o);
            let k = 1.0 / dot(o, p.o).max(0.35);
            out.push(mix(&p, &q, mul(o, k), 0.5));
            continue;
        }
        let turn = fm::acosf(cos.clamp(-1.0, 1.0));
        let m = (turn / 0.26).ceil().max(1.0) as usize;
        for i in 0..=m {
            let t = i as f32 / m as f32;
            let (x, y) = (fm::sinf(turn * (1.0 - t)), fm::sinf(turn * t));
            let o = if turn > 1e-3 { norm_or(add(mul(p.o, x), mul(q.o, y)), p.o) } else { p.o };
            out.push(mix(&p, &q, o, t));
        }
    }
    if shut && let Some(f) = out.first().copied() {
        out.push(f);
    }
    out
}

fn profile(p: V3, n: V3, q: &Post, thick: f32, arc: usize) -> (Row, Row) {
    let side = norm_or(q.o, X);
    let at = |x: f32, y: f32, a: f32, b: f32| (madd(madd(p, q.o, x), n, y), add(mul(side, a), mul(n, b)));
    let (r, deep) = (q.round, q.deep.max(thick));
    let (mut out, mut own) = (Vec::with_capacity(arc * 2 + 4), Vec::with_capacity(arc * 2 + 4));
    let mut both = |x: f32, y: f32, a: f32, b: f32, hold: Option<V2>| {
        out.push(at(x, y, a, b));
        let [u, v] = hold.unwrap_or([x - a * thick, y - b * thick]);
        own.push(at(u, v, -a, -b));
    };
    let angle = |k: usize| { let a = fm::PIF * 0.5 * k as f32 / arc as f32; (fm::sinf(a), fm::cosf(a)) };
    let corner = (r < thick).then_some([r - thick, -thick]);
    if r > 0.0 {
        (0..=arc).for_each(|k| { let (s, c) = angle(k); both(r * s, -r * (1.0 - c), s, c, corner) });
    } else {
        both(0.0, 0.0, 1.0, 0.0, corner);
    }
    let turn = r.max(thick + 5e-4);
    if q.lip > 0.0 && deep > r + turn {
        both(r, turn - deep, 1.0, 0.0, None);
        (1..=arc).for_each(|k| { let (s, c) = angle(k); both(r - turn * (1.0 - c), turn - deep - turn * s, c, -s, None) });
        both(r - turn - q.lip, -deep, 0.0, -1.0, None);
    } else if deep > r {
        both(r, -deep, 1.0, 0.0, None);
    }
    (out, own)
}

fn glide(p: &[V3], start: V3, t: f32) -> (V3, V3) {
    let n = p.len() - 1;
    let x = t.clamp(0.0, 1.0) * n as f32;
    let i = (x as usize).min(n - 1);
    let u = x - i as f32;
    let way = |k: usize| if k == 0 { mul(start, dist(p[0], p[1])) } else if k == n { sub(p[n], p[n - 1]) } else { mul(sub(p[k + 1], p[k - 1]), 0.5) };
    let (a, b, d, e) = (p[i], p[i + 1], way(i), way(i + 1));
    let (u2, u3) = (u * u, u * u * u);
    let at = add(add(mul(a, 2.0 * u3 - 3.0 * u2 + 1.0), mul(d, u3 - 2.0 * u2 + u)), add(mul(b, 3.0 * u2 - 2.0 * u3), mul(e, u3 - u2)));
    let go = add(add(mul(a, 6.0 * u2 - 6.0 * u), mul(d, 3.0 * u2 - 4.0 * u + 1.0)), add(mul(b, 6.0 * u - 6.0 * u2), mul(e, 3.0 * u2 - 2.0 * u)));
    (at, norm_or(go, start))
}

fn duct(rows: &mut [Vec<(V3, V3)>], way: V3, d: &Duct) {
    let ends: Vec<V3> = rows.iter().map(|r| r[r.len() - 1].0).collect();
    let own: Vec<V3> = rows.iter().map(|r| if r.len() > 1 { sub(norm_or(sub(r[r.len() - 1].0, r[r.len() - 2].0), way), way) } else { [0.0; 3] }).collect();
    let m = ends.len() - 1;
    let mid = mul(ends[..m].iter().fold([0f32; 3], |s, p| add(s, *p)), 1.0 / m as f32);
    let path: Vec<V3> = std::iter::once(mid).chain(d.to.iter().copied()).collect();
    let steps = path.len() * 14;
    let mut last = way;
    let mut turn = [X, Y, Z];
    let mut rings: Vec<Vec<V3>> = Vec::with_capacity(steps);
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        let (at, go) = glide(&path, way, t);
        let axis = cross(last, go);
        let l = len(axis);
        if l > 1e-6 {
            let a = fm::atan2f(l, dot(last, go));
            turn = turn.map(|v| rotate(v, mul(axis, 1.0 / l), a));
        }
        last = go;
        let s = t * t * (3.0 - 2.0 * t);
        let size = 1.0 + (d.scale - 1.0) * s;
        let u = (t * (path.len() - 1) as f32).min(1.0);
        let lean = dist(path[0], path[1]) * u * (1.0 - u) * (1.0 - u);
        rings.push(ends.iter().zip(&own).map(|(e, o)| { let q = sub(*e, mid); let q = madd(q, way, -dot(q, way) * s); add(madd(at, *o, lean), mul(add(add(mul(turn[0], q[0]), mul(turn[1], q[1])), mul(turn[2], q[2])), size)) }).collect());
    }
    let n = ends.len();
    let get = |k: i64, j: usize| if k < 0 { ends[j] } else { rings[(k as usize).min(steps - 1)][j] };
    for (j, r) in rows.iter_mut().enumerate() {
        let (l, h) = (if j == 0 { n - 2 } else { j - 1 }, if j + 1 == n { 1 } else { j + 1 });
        let was = r[r.len() - 1].1;
        for k in 0..steps as i64 {
            let o = cross(sub(get(k + 1, j), get(k - 1, j)), sub(get(k, h), get(k, l)));
            r.push((get(k, j), norm_or(o, was)));
        }
    }
}

fn rotate(v: V3, k: V3, a: f32) -> V3 {
    let (s, c) = (fm::sinf(a), fm::cosf(a));
    add(add(mul(v, c), mul(cross(k, v), s)), mul(k, dot(k, v) * (1.0 - c)))
}

fn strip(m: &mut Mesh, rows: &[Row], flip: bool, mat: u16) {
    let (mut far, base, high) = (0f32, m.nv() as u32, rows[0].len() as u32);
    for (j, r) in rows.iter().enumerate() {
        far += if j > 0 { dist(r[0].0, rows[j - 1][0].0) } else { 0.0 };
        let mut deep = 0f32;
        for (k, (p, n)) in r.iter().enumerate() {
            deep += if k > 0 { dist(*p, r[k - 1].0) } else { 0.0 };
            m.push(*p, *n, [far, deep], [255; 4]);
        }
    }
    for j in 0..rows.len() as u32 - 1 {
        for k in 0..high - 1 {
            let (a, b, c, d) = (base + j * high + k, base + j * high + k + 1, base + (j + 1) * high + k, base + (j + 1) * high + k + 1);
            for t in [[a, b, c], [c, b, d]] {
                let q = t.map(|i| m.pos[i as usize]);
                if q[0] != q[1] && q[1] != q[2] && q[2] != q[0] {
                    m.push_tri(t[0], if flip { t[2] } else { t[1] }, if flip { t[1] } else { t[2] }, mat);
                }
            }
        }
    }
}

fn level(rows: &mut [Row]) {
    let most = rows.iter().map(Vec::len).max().unwrap_or(0);
    rows.iter_mut().for_each(|r| while r.len() < most { r.push(r[r.len() - 1]) });
}

fn face(m: &mut Mesh, w: &Work, at: &[V3], flip: bool) {
    let mut ids: Vec<u32> = vec![u32::MAX; w.p.len()];
    for t in &w.tris {
        let q = t.map(|i| w.p[i as usize]);
        if q[0] == q[1] || q[1] == q[2] || q[2] == q[0] {
            continue;
        }
        let t = t.map(|i| { let k = i as usize; if ids[k] == u32::MAX { ids[k] = m.push(at[k], if flip { mul(w.n[k], -1.0) } else { w.n[k] }, w.uv[k], [255; 4]) } ids[k] });
        m.push_tri(t[0], if flip { t[2] } else { t[1] }, if flip { t[1] } else { t[2] }, 0);
    }
}

pub fn build(w: &Work, hems: &[Hem], thick: f32, arc: usize) -> Mesh {
    let mut m = Mesh::new();
    m.mat("default");
    face(&mut m, w, &w.p, false);
    let mut inner: Vec<V3> = w.p.iter().zip(&w.n).map(|(p, n)| madd(*p, *n, -thick)).collect();
    for (c, shut) in chains(w) {
        if thick <= 0.0 && c.iter().all(|e| { let h = &hems[e.1.cut]; h.round <= 0.0 && h.deep <= 0.0 && h.duct.is_none() }) {
            continue;
        }
        let mut posts = posts(w, &c, shut, hems);
        let pipe = c.first().filter(|_| shut).and_then(|e| hems[e.1.cut].duct.as_ref());
        let bare = pipe.is_none() && posts.iter().all(|q| q.deep <= thick * 1.01);
        if thick > 0.0 && bare {
            posts.iter_mut().for_each(|q| q.round = q.round.min(thick * 0.45));
        }
        let (mut out, mut own): (Vec<Row>, Vec<Row>) = posts.iter().map(|q| profile(w.p[q.v as usize], w.n[q.v as usize], q, thick, arc)).unzip();
        level(&mut out);
        level(&mut own);
        if let Some(d) = pipe {
            let way = norm_or(posts.iter().fold([0f32; 3], |s, q| sub(s, w.n[q.v as usize])), mul(Y, -1.0));
            let had = out[0].len();
            duct(&mut out, way, d);
            own.iter_mut().zip(&out).for_each(|(o, r)| o.extend(r[had..].iter().map(|(p, n)| (madd(*p, *n, -thick), mul(*n, -1.0)))));
        }
        strip(&mut m, &out, false, (thick > 0.0 && bare) as u16);
        if thick <= 0.0 {
            continue;
        }
        let seat = |q: &Post| madd(w.p[q.v as usize], w.n[q.v as usize], -thick);
        if bare {
            let foot: Vec<Row> = out.iter().zip(&posts).map(|(r, q)| { let n = mul(w.n[q.v as usize], -1.0); vec![(r[r.len() - 1].0, n), (seat(q), n)] }).collect();
            strip(&mut m, &foot, false, 1);
            continue;
        }
        let mut pull: HashMap<u32, (V3, f32)> = HashMap::new();
        for q in posts.iter().filter(|q| q.round < thick) {
            let e = pull.entry(q.v).or_insert(([0.0; 3], 0.0));
            *e = (madd(e.0, q.o, q.round - thick), e.1 + 1.0);
        }
        pull.iter().for_each(|(v, (d, k))| inner[*v as usize] = madd(inner[*v as usize], *d, 1.0 / k));
        own.iter_mut().zip(&posts).for_each(|(r, q)| r.insert(0, (inner[q.v as usize], mul(w.n[q.v as usize], -1.0))));
        strip(&mut m, &own, true, 0);
        let cap: Vec<Row> = out.iter().zip(&own).map(|(a, b)| {
            let (p, q) = (a[a.len() - 1].0, b[b.len() - 1].0);
            let from = a.iter().rev().map(|x| x.0).find(|x| dist(*x, p) > 1e-6).unwrap_or(q);
            let n = norm_or(sub(p, from), Y);
            vec![(p, n), (q, n)]
        }).collect();
        strip(&mut m, &cap, false, 1);
    }
    if thick > 0.0 {
        face(&mut m, w, &inner, true);
    }
    m
}
