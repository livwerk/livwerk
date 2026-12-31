use crate::ttf::{Font, flatten};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals, sweep};

pub struct Opts {
    pub size: f32,
    pub depth: f32,
    pub line: f32,
    pub spacing: f32,
    pub align: f32,
    pub steps: u32,
}

fn area2(p: &[[f32; 2]]) -> f32 {
    let n = p.len();
    (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum()
}

fn inside(p: &[[f32; 2]], q: [f32; 2]) -> bool {
    let n = p.len();
    let mut c = false;
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            c = !c;
        }
    }
    c
}

pub fn layout(fonts: &[Font], text: &str, o: &Opts) -> (Vec<Vec<[f32; 2]>>, Vec<char>) {
    let (mut polys, mut missing) = (Vec::new(), Vec::new());
    for (li, line) in text.split('\n').enumerate() {
        let mut glyphs = Vec::new();
        let mut pen = 0.0f32;
        for ch in line.chars() {
            let Some((fi, g)) = fonts.iter().enumerate().find_map(|(i, f)| Some((i, f.glyph(ch))).filter(|x| x.1 != 0)) else {
                if !ch.is_whitespace() && !missing.contains(&ch) {
                    missing.push(ch);
                }
                pen += o.size * (0.33 + o.spacing);
                continue;
            };
            let f = &fonts[fi];
            let s = o.size / f.upem;
            glyphs.push((fi, g, pen, s));
            pen += f.advance(g) * s + o.size * o.spacing;
        }
        let shift = -pen * o.align;
        let y0 = -(li as f32) * o.size * o.line;
        for (fi, g, x0, s) in glyphs {
            for c in fonts[fi].outline(g) {
                let mut p: Vec<[f32; 2]> = flatten(&c, o.steps).into_iter().map(|q| [x0 + shift + q[0] * s, y0 + q[1] * s]).collect();
                p.dedup();
                if p.len() >= 3 && area2(&p).abs() > 0.0 {
                    polys.push(p);
                }
            }
        }
    }
    (polys, missing)
}

pub fn solid(mat: &str, polys: &[Vec<[f32; 2]>], depth: f32) -> Mesh {
    let n = polys.len();
    let depth_of: Vec<usize> = (0..n).map(|i| (0..n).filter(|&j| j != i && inside(&polys[j], polys[i][0])).count()).collect();
    let mut out = Mesh::new();
    for i in 0..n {
        if depth_of[i] % 2 == 1 {
            continue;
        }
        let holes: Vec<Vec<[f32; 2]>> = (0..n).filter(|&h| {
            depth_of[h] == depth_of[i] + 1 && inside(&polys[i], polys[h][0]) && {
                let best = (0..n).filter(|&k| depth_of[k] == depth_of[i] && inside(&polys[k], polys[h][0])).min_by(|a, b| area2(&polys[*a]).abs().total_cmp(&area2(&polys[*b]).abs()).then(a.cmp(b)));
                best == Some(i)
            }
        }).map(|h| polys[h].clone()).collect();
        let part = sweep::extrude(mat, &polys[i], &holes, depth, 40.0);
        out.append(&part, Xf::ID);
    }
    for p in out.pos.iter_mut() {
        *p = [-p[0], p[2], -p[1]];
    }
    for t in 0..out.nt() {
        out.idx.swap(t * 3 + 1, t * 3 + 2);
    }
    normals::auto(&mut out, 40.0);
    out
}
