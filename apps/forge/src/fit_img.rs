use crate::cam::Cam;
use crate::stage::{Stage, Tex};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Shape2 {
    pub w: usize,
    pub h: usize,
    pub on: Vec<bool>,
    pub edge: Vec<bool>,
    pub far: Vec<f32>,
    pub far_in: Vec<f32>,
    pub hue: Vec<V3>,
    pub lo: V2,
    pub hi: V2,
    pub count: usize,
}

fn spread(seed: &[bool], w: usize, h: usize) -> Vec<f32> {
    let big = (w + h) as f32;
    let mut d: Vec<f32> = seed.iter().map(|s| if *s { 0.0 } else { big }).collect();
    let step = [(1i32, 0i32, 1.0f32), (0, 1, 1.0), (1, 1, 1.4142), (-1, 1, 1.4142)];
    for pass in 0..2 {
        for q in 0..w * h {
            let i = if pass == 0 { q } else { w * h - 1 - q };
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            for (dx, dy, c) in step {
                let s = if pass == 0 { -1 } else { 1 };
                let (a, b) = (x + dx * s, y + dy * s);
                if a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h {
                    d[i] = d[i].min(d[b as usize * w + a as usize] + c);
                }
            }
        }
    }
    d
}

pub fn shape(w: usize, h: usize, on: Vec<bool>, inner: &[bool], hue: Vec<V3>) -> Shape2 {
    let at = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && on[y as usize * w + x as usize];
    let edge: Vec<bool> = (0..w * h).map(|i| {
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        on[i] && !(at(x - 1, y) && at(x + 1, y) && at(x, y - 1) && at(x, y + 1))
    }).collect();
    let (mut lo, mut hi, mut count) = ([w as f32, h as f32], [0.0f32; 2], 0);
    for i in (0..w * h).filter(|i| on[*i]) {
        let p = [(i % w) as f32, (i / w) as f32];
        (lo, hi) = ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0] + 1.0), hi[1].max(p[1] + 1.0)]);
        count += 1;
    }
    let (far, far_in) = (spread(&edge, w, h), spread(inner, w, h));
    Shape2 { w, h, on, edge, far, far_in, hue, lo, hi, count }
}

pub fn lab(c: V3) -> V3 {
    let l = [0.4122 * c[0] + 0.5363 * c[1] + 0.0514 * c[2], 0.2119 * c[0] + 0.6807 * c[1] + 0.1074 * c[2], 0.0883 * c[0] + 0.2817 * c[1] + 0.6300 * c[2]].map(|x| fm::cbrtf(x.max(0.0)));
    [0.2105 * l[0] + 0.7936 * l[1] - 0.0041 * l[2], 1.9780 * l[0] - 2.4286 * l[1] + 0.4506 * l[2], 0.0259 * l[0] + 0.7828 * l[1] - 0.8087 * l[2]]
}

pub fn small(t: &Tex, most: u32) -> (usize, usize, Vec<V3>, Vec<f32>) {
    let k = (t.w.max(t.h) as f32 / most as f32).max(1.0);
    let (w, h) = (((t.w as f32 / k).round() as usize).max(1), ((t.h as f32 / k).round() as usize).max(1));
    let (mut col, mut al) = (Vec::with_capacity(w * h), Vec::with_capacity(w * h));
    for y in 0..h {
        for x in 0..w {
            let (mut c, mut a, mut n) = ([0f32; 3], 0f32, 0f32);
            let (x0, x1) = ((x as f32 * t.w as f32 / w as f32) as u32, (((x + 1) as f32 * t.w as f32 / w as f32) as u32).max(1));
            let (y0, y1) = ((y as f32 * t.h as f32 / h as f32) as u32, (((y + 1) as f32 * t.h as f32 / h as f32) as u32).max(1));
            for j in y0..y1.max(y0 + 1).min(t.h) {
                for i in x0..x1.max(x0 + 1).min(t.w) {
                    let p = t.at(i, j);
                    c = add(c, [0, 1, 2].map(|k| crate::color::to_linear(p[k])));
                    a += p[3] as f32 / 255.0;
                    n += 1.0;
                }
            }
            col.push(lab(mul(c, 1.0 / n.max(1.0))));
            al.push(a / n.max(1.0));
        }
    }
    (w, h, col, al)
}

fn inside(p: V2, v: &[V2]) -> bool {
    let mut c = false;
    let mut j = v.len() - 1;
    for i in 0..v.len() {
        if (v[i][1] > p[1]) != (v[j][1] > p[1]) && p[0] < (v[j][0] - v[i][0]) * (p[1] - v[i][1]) / (v[j][1] - v[i][1]) + v[i][0] {
            c = !c;
        }
        j = i;
    }
    c
}

pub fn photo(t: &Tex, most: u32, outline: &[V2]) -> Result<Shape2, String> {
    let (w, h, col, al) = small(t, most);
    let holes = al.iter().filter(|a| **a < 0.5).count();
    let mut on: Vec<bool> = if outline.len() >= 3 {
        let (sx, sy) = (t.w as f32 / w as f32, t.h as f32 / h as f32);
        (0..w * h).map(|i| inside([((i % w) as f32 + 0.5) * sx, ((i / w) as f32 + 0.5) * sy], outline)).collect()
    } else if holes * 50 > w * h {
        al.iter().map(|a| *a >= 0.5).collect()
    } else {
        ground(&col, w, h)
    };
    keep_big(&mut on, w, h);
    let n = on.iter().filter(|x| **x).count();
    if n * 100 < w * h * 2 || n * 100 > w * h * 92 {
        return Err(format!("The subject does not stand out in the photo (only {}% of the picture was recognized): the background is too busy. Trace it with --outline \"x,y x,y …\" (pixels, top left is 0,0), or use a PNG with a transparent background", n * 100 / (w * h)));
    }
    let g = |x: usize, y: usize| col[y * w + x];
    let mut sharp = vec![0f32; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let (a, b) = (sub(g(x + 1, y), g(x - 1, y)), sub(g(x, y + 1), g(x, y - 1)));
            sharp[y * w + x] = fm::sqrtf(dot(a, a) + dot(b, b));
        }
    }
    let mut l: Vec<f32> = (0..w * h).filter(|i| on[*i]).map(|i| sharp[i]).collect();
    l.sort_by(f32::total_cmp);
    let cut = l.get(l.len() * 82 / 100).copied().unwrap_or(1.0).max(0.03);
    let inner: Vec<bool> = (0..w * h).map(|i| on[i] && sharp[i] >= cut).collect();
    Ok(shape(w, h, on, &inner, col))
}

fn ground(col: &[V3], w: usize, h: usize) -> Vec<bool> {
    let border: Vec<usize> = (0..w * h).filter(|i| i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1).collect();
    let mut out = vec![false; w * h];
    let mut todo: Vec<usize> = Vec::new();
    let mut mids: Vec<V3> = Vec::new();
    for i in &border {
        if !mids.iter().any(|m| dist(*m, col[*i]) < 0.05) && mids.len() < 24 {
            mids.push(col[*i]);
        }
    }
    let count: Vec<usize> = mids.iter().map(|m| border.iter().filter(|i| dist(*m, col[**i]) < 0.07).count()).collect();
    let mids: Vec<V3> = mids.iter().zip(&count).filter(|(_, n)| **n * 20 > border.len()).map(|x| *x.0).collect();
    for i in border {
        if mids.iter().any(|m| dist(*m, col[i]) < 0.09) && !out[i] {
            out[i] = true;
            todo.push(i);
        }
    }
    while let Some(i) = todo.pop() {
        let (x, y) = (i % w, i / w);
        let mut go = |j: usize| {
            if !out[j] && dist(col[i], col[j]) < 0.028 && mids.iter().any(|m| dist(*m, col[j]) < 0.16) {
                out[j] = true;
                todo.push(j);
            }
        };
        if x > 0 { go(i - 1) }
        if x + 1 < w { go(i + 1) }
        if y > 0 { go(i - w) }
        if y + 1 < h { go(i + w) }
    }
    let mut fill: Vec<V3> = col.to_vec();
    let mean = (0..w * h).filter(|i| out[*i]).fold(([0.0; 3], 0.0f32), |s, i| (add(s.0, col[i]), s.1 + 1.0));
    let mean = mul(mean.0, 1.0 / mean.1.max(1.0));
    (0..w * h).filter(|i| !out[*i]).for_each(|i| fill[i] = mean);
    for _ in 0..(w + h) / 2 {
        for back in [false, true] {
            for q in 0..w * h {
                let i = if back { w * h - 1 - q } else { q };
                if out[i] {
                    continue;
                }
                let (x, y) = (i % w, i / w);
                let l = [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), (y > 0).then(|| i - w), (y + 1 < h).then_some(i + w)];
                let n = l.iter().flatten().count() as f32;
                fill[i] = mul(l.iter().flatten().fold([0.0; 3], |s, j| add(s, fill[*j])), 1.0 / n);
            }
        }
    }
    let like: Vec<bool> = (0..w * h).map(|i| !out[i] && dist(col[i], fill[i]) < 0.075).collect();
    let mut seen = vec![false; w * h];
    for s in 0..w * h {
        if !like[s] || seen[s] {
            continue;
        }
        let (mut l, mut k) = (vec![s], 0);
        seen[s] = true;
        while k < l.len() {
            let i = l[k];
            k += 1;
            let (x, y) = (i % w, i / w);
            for j in [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), (y > 0).then(|| i - w), (y + 1 < h).then_some(i + w)].into_iter().flatten() {
                if like[j] && !seen[j] {
                    seen[j] = true;
                    l.push(j);
                }
            }
        }
        if l.len() * 700 > w * h {
            l.iter().for_each(|i| out[*i] = true);
        }
    }
    out.iter().map(|b| !*b).collect()
}

fn keep_big(on: &mut [bool], w: usize, h: usize) {
    let mut tag = vec![0u32; w * h];
    let mut sizes = vec![0usize];
    for s in 0..w * h {
        if !on[s] || tag[s] != 0 {
            continue;
        }
        let k = sizes.len() as u32;
        sizes.push(0);
        let mut todo = vec![s];
        tag[s] = k;
        while let Some(i) = todo.pop() {
            sizes[k as usize] += 1;
            let (x, y) = (i % w, i / w);
            for j in [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), (y > 0).then(|| i - w), (y + 1 < h).then_some(i + w)].into_iter().flatten() {
                if on[j] && tag[j] == 0 {
                    tag[j] = k;
                    todo.push(j);
                }
            }
        }
    }
    let most = sizes.iter().copied().max().unwrap_or(0);
    for i in 0..w * h {
        on[i] &= sizes[tag[i] as usize] * 12 >= most && tag[i] != 0;
    }
}

pub struct Soup2 {
    pub tris: Vec<[V3; 3]>,
    pub part: Vec<u32>,
    pub hue: Vec<V3>,
    pub mid: V3,
    pub big: f32,
}

pub fn soup(st: &Stage) -> Soup2 {
    let (mut tris, mut part, mut hue) = (Vec::new(), Vec::new(), Vec::new());
    for (k, (_, o)) in st.objs.iter().enumerate() {
        let m = &o.mesh;
        let cols: Vec<V3> = m.mats.iter().map(|n| {
            let m = st.mat(n);
            let mut c = [m.base[0], m.base[1], m.base[2]];
            if let Some(t) = m.base_tex.as_ref().and_then(|t| st.texs.get(t)) {
                let step = (t.px.len() / 4 / 200).max(1);
                let l: Vec<[u8; 4]> = t.px.as_chunks::<4>().0.iter().step_by(step).copied().collect();
                let s = l.iter().fold([0.0f32; 3], |s, p| add(s, [0, 1, 2].map(|k| crate::color::to_linear(p[k]))));
                c = [0, 1, 2].map(|k| c[k] * s[k] / l.len().max(1) as f32);
            }
            lab(c)
        }).collect();
        for x in o.places() {
            for t in 0..m.nt() {
                tris.push(m.tri_pos(t).map(|p| x.point(p)));
                part.push(k as u32);
                hue.push(cols.get(m.tri_mat[t] as usize).copied().unwrap_or([0.6, 0.0, 0.0]));
            }
        }
    }
    let (lo, hi) = tris.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    Soup2 { mid: mul(add(lo, hi), 0.5), big: dist(lo, hi).max(1e-6), tris, part, hue }
}

pub fn camera(s: &Soup2, yaw: f32, pitch: f32, wide: f32) -> Cam {
    let d = [fm::sinf(rad(yaw)) * fm::cosf(rad(pitch)), fm::sinf(rad(pitch)), fm::cosf(rad(yaw)) * fm::cosf(rad(pitch))];
    let fov = wide.clamp(4.0, 80.0);
    Cam::look(madd(s.mid, d, s.big * 0.5 / fm::sinf(rad(fov * 0.5))), s.mid, Y, fov)
}

pub struct Fitted {
    pub shape: Shape2,
    pub nrm: Vec<V3>,
}

pub fn draw(s: &Soup2, cam: &Cam, like: &Shape2, roll: f32) -> Option<Fitted> {
    let (sr, cr) = (fm::sinf(rad(roll)), fm::cosf(rad(roll)));
    let look = |p: V3| -> V3 {
        let v = sub(p, cam.pos);
        let z = dot(v, cam.fwd).max(1e-5);
        let (x, y) = (dot(v, cam.right) / z / cam.tan_half, -dot(v, cam.up) / z / cam.tan_half);
        [x * cr - y * sr, x * sr + y * cr, z]
    };
    let pts: Vec<[V3; 3]> = s.tris.iter().map(|t| t.map(look)).collect();
    let (lo, hi) = pts.iter().flatten().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    let (sw, sh) = (hi[0] - lo[0], hi[1] - lo[1]);
    let (tw, th) = (like.hi[0] - like.lo[0], like.hi[1] - like.lo[1]);
    if sw <= 0.0 || sh <= 0.0 || tw <= 0.0 || th <= 0.0 {
        return None;
    }
    let zoom = fm::sqrtf(tw * th / (sw * sh)).clamp(tw.min(th) / sw.max(sh) * 0.3, (tw / sw).max(th / sh));
    let shift = [(like.lo[0] + like.hi[0]) * 0.5 - (lo[0] + hi[0]) * 0.5 * zoom, (like.lo[1] + like.hi[1]) * 0.5 - (lo[1] + hi[1]) * 0.5 * zoom];
    let (w, h) = (like.w, like.h);
    let mut z = vec![f32::INFINITY; w * h];
    let mut who = vec![(u32::MAX, [0f32; 3], [0f32; 3]); w * h];
    for (k, t) in pts.iter().enumerate() {
        let p = t.map(|p| [p[0] * zoom + shift[0], p[1] * zoom + shift[1], 1.0 / p[2]]);
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area.abs() < 1e-9 {
            continue;
        }
        let x0 = p.iter().map(|q| q[0]).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let y0 = p.iter().map(|q| q[1]).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let x1 = (p.iter().map(|q| q[0]).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(w);
        let y1 = (p.iter().map(|q| q[1]).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(h);
        let mut n = None;
        for y in y0..y1 {
            for x in x0..x1 {
                let q = [x as f32 + 0.5, y as f32 + 0.5];
                let e = |a: usize, b: usize| ((p[b][0] - p[a][0]) * (q[1] - p[a][1]) - (p[b][1] - p[a][1]) * (q[0] - p[a][0])) / area;
                let (a, b, c) = (e(1, 2), e(2, 0), e(0, 1));
                if a < 0.0 || b < 0.0 || c < 0.0 {
                    continue;
                }
                let d = 1.0 / (a * p[0][2] + b * p[1][2] + c * p[2][2]);
                let i = y * w + x;
                if d < z[i] {
                    z[i] = d;
                    let n = *n.get_or_insert_with(|| norm_or(cross(sub(s.tris[k][1], s.tris[k][0]), sub(s.tris[k][2], s.tris[k][0])), Y));
                    who[i] = (s.part[k], n, s.hue[k]);
                }
            }
        }
    }
    let on: Vec<bool> = z.iter().map(|z| z.is_finite()).collect();
    let inner: Vec<bool> = (0..w * h).map(|i| {
        on[i] && [(i % w + 1 < w).then_some(i + 1), (i / w + 1 < h).then_some(i + w)].into_iter().flatten().any(|j| on[j] && (who[i].0 != who[j].0 || dot(who[i].1, who[j].1) < 0.8 || (z[i] - z[j]).abs() > s.big * 0.03))
    }).collect();
    let hue = who.iter().map(|x| x.2).collect();
    let nrm = who.iter().map(|x| [dot(x.1, cam.right), dot(x.1, cam.up), -dot(x.1, cam.fwd)]).collect();
    Some(Fitted { shape: shape(w, h, on, &inner, hue), nrm })
}

pub fn score(a: &Shape2, b: &Shape2) -> (f32, f32) {
    let size = fm::sqrtf(b.count.max(1) as f32);
    let (mut both, mut any) = (0usize, 0usize);
    let near = 0.012 * fm::sqrtf((b.hi[0] - b.lo[0]).powi(2) + (b.hi[1] - b.lo[1]).powi(2)).max(1.0) + 0.5;
    let mut fits = [0usize; 2];
    let mut all = [0usize; 2];
    let (mut d, mut n, mut hue, mut nh) = (0f32, 0f32, 0f32, 0f32);
    let (mut e, mut ne) = (0f32, 0f32);
    let mut mean = [[0f32; 3]; 2];
    for i in 0..a.on.len() {
        both += (a.on[i] && b.on[i]) as usize;
        any += (a.on[i] || b.on[i]) as usize;
        for (k, (x, y)) in [(a, b), (b, a)].into_iter().enumerate() {
            if x.on[i] {
                all[k] += 1;
                fits[k] += (y.on[i] || y.far[i] <= near) as usize;
            }
        }
        if a.edge[i] {
            (d, n) = (d + b.far[i].min(size * 0.5), n + 1.0);
        }
        if b.edge[i] {
            (d, n) = (d + a.far[i].min(size * 0.5), n + 1.0);
        }
        if a.on[i] && b.on[i] {
            mean = [add(mean[0], a.hue[i]), add(mean[1], b.hue[i])];
            nh += 1.0;
            if a.far_in[i] == 0.0 && a.far[i] > 1.5 {
                (e, ne) = (e + b.far_in[i].min(size * 0.2), ne + 1.0);
            }
        }
    }
    let mean = mean.map(|m| mul(m, 1.0 / nh.max(1.0)));
    for i in (0..a.on.len()).filter(|i| a.on[*i] && b.on[*i]) {
        let (x, y) = (sub(a.hue[i], mean[0]), sub(b.hue[i], mean[1]));
        let q = [(x[0] - y[0]) * 0.5, x[1] - y[1], x[2] - y[2]];
        hue += fm::sqrtf(dot(q, q)).min(0.3);
    }
    let iou = both as f32 / any.max(1) as f32;
    (1.0 - iou + 3.0 * d / n.max(1.0) / size + 1.2 * e / ne.max(1.0) / size + 0.9 * hue / nh.max(1.0), (fits[0] + fits[1]) as f32 / (all[0] + all[1]).max(1) as f32)
}
