use crate::bool_class::Op;
use crate::bool_isect::{P3, cross, dot, norm};
use crate::bool_kernel::Solid;
use crate::bool_net::{Net, area, next};
use crate::bool_solid::{SAME, level, solid};
use crate::bool_trim::{SHORT, trim};
use crate::bool_weave::weave;
use crate::bool_zone::{Cloth, low};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals, topo};

const GAP: f64 = 2.4e-5;

#[derive(Clone)]
pub struct Seam {
    pub p: P3,
    pub n: [P3; 2],
    pub d: [P3; 2],
    pub s: [[P3; 2]; 2],
}

pub struct Done {
    pub mesh: Mesh,
    pub cut: usize,
    pub touch: usize,
    pub seams: Vec<Vec<Seam>>,
}

fn apart(net: &mut Net) -> usize {
    let mut touch = 0;
    for _ in 0..12 {
        let mut e: Vec<(u32, u32, u32)> = net.live().flat_map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).map(|h| (net.a(h), net.b(h), h)).filter(|x| x.0 < x.1).collect();
        e.sort_unstable();
        let twice: Vec<(u32, u32)> = e.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)).flat_map(|l| l[1..].iter().map(|x| (l[0].2, x.2))).collect();
        for (h, g) in &twice {
            if net.a(*h) == net.a(*g) && net.b(*h) == net.b(*g) {
                net.cut2(*h, *g);
            }
        }
        let mut ids: Vec<u32> = net.live().flat_map(|t| net.tri[t as usize]).collect();
        ids.sort_unstable();
        ids.dedup();
        let at: Vec<V3> = ids.iter().map(|v| net.at(*v).map(|x| x as f32)).collect();
        let w = topo::weld(&at, SAME * 1.1);
        if w.n == ids.len() {
            break;
        }
        let mut by: Vec<(u32, u32)> = ids.iter().zip(&w.class).map(|(v, c)| (*c, *v)).collect();
        by.sort_unstable();
        for l in by.chunk_by(|a, b| a.0 == b.0).filter(|l| l.len() > 1) {
            let near = l.iter().enumerate().find_map(|(i, x)| {
                let h = net.head[x.1 as usize];
                (net.alive(h) && net.a(h) == x.1).then(|| l[i + 1..].iter().find_map(|y| net.joined(x.1, y.1)))?
            });
            if let Some(h) = near {
                net.squash(h);
                continue;
            }
            touch += 1;
            let to: Vec<P3> = l.iter().map(|x| net.normal(x.1)).collect();
            for (i, (x, n)) in l.iter().zip(to).enumerate() {
                let d = GAP * (1.0 + 0.6 * i as f64);
                (0..3).for_each(|k| net.pos[x.1 as usize][k] -= n[k] * d);
            }
        }
    }
    touch
}

fn sew(net: &Net, cloth: &Cloth, crease: Option<f32>) -> Mesh {
    let mut out = Mesh::new();
    out.mats = if cloth.a.mats.is_empty() { vec![String::new()] } else { cloth.a.mats.clone() };
    cloth.b.mats.iter().for_each(|m| drop(out.mat(m)));
    let mut last = (u32::MAX, None);
    for t in net.live() {
        let tag = net.tag[t as usize];
        if last.0 != tag {
            last = (tag, Some(cloth.plane(tag)));
        }
        let Some(plane) = &last.1 else { continue };
        let p = net.corners(t);
        let n = norm(area(p)).map(|x| x as f32);
        let slim = low(p) < 1e-4;
        let ids = p.map(|q| {
            let a = plane.at(q);
            let own = norm_or([a[6], a[7], a[8]], n);
            out.push(q.map(|x| x as f32), if slim || engine_core_mesh::v::dot(own, n) > 0.2 { own } else { n }, [a[0], a[1]], [2, 3, 4, 5].map(|k| (a[k] + 0.5).clamp(0.0, 255.0) as u8))
        });
        out.push_tri(ids[0], ids[1], ids[2], cloth.mat(tag));
    }
    if let Some(c) = crease {
        normals::auto(&mut out, c);
    }
    normals::merge_same(&mut out);
    out
}

fn seams(net: &Net, cloth: &Cloth) -> Vec<Vec<Seam>> {
    let first = |h: u32| cloth.first(net.tag[h as usize / 3]);
    let edge = |h: u32| first(h) && !first(net.twin(h));
    let mut seen = vec![false; net.tri.len() * 3];
    let mut out = Vec::new();
    for h in net.live().flat_map(|t| [t * 3, t * 3 + 1, t * 3 + 2]) {
        let (mut l, mut x) = (Vec::new(), h);
        while edge(x) && !seen[x as usize] {
            seen[x as usize] = true;
            let (a, b) = (net.at(net.a(x)), net.at(net.b(x)));
            let e = norm(crate::bool_isect::sub(b, a));
            let n = [x, net.twin(x)].map(|y| cloth.front(net.tag[y as usize / 3]));
            let s = [a, b].map(|p| [0, 1].map(|k| { let t = cloth.plane(net.tag[[x, net.twin(x)][k] as usize / 3]).at(p); let m = norm([t[6], t[7], t[8]].map(|v| v as f64)); if dot(m, n[k]) > 0.5 { m } else { n[k] } }));
            l.push(Seam { p: a, n, s, d: [norm(cross(n[0], e)), norm(cross(e, n[1]))] });
            x = next(x);
            while !edge(x) {
                x = next(net.twin(x));
            }
        }
        if !l.is_empty() {
            out.push(l);
        }
    }
    out
}

pub fn sure(a: &Mesh, b: &Mesh, op: Op, crease: Option<f32>, rims: bool) -> Result<Done, (bool, V3)> {
    let (mut p, sa, ta) = solid(a).map_err(|e| (true, e.map(|x| x as f32)))?;
    let (mut q, sb, tb) = solid(b).map_err(|e| (false, e.map(|x| x as f32)))?;
    let (lo, hi) = { let (x, y) = (a.bounds(), b.bounds()); (vmin(x.0, y.0), vmax(x.1, y.1)) };
    let unit = (dist(lo, hi) as f64 * 2e-6).max(SHORT) / SHORT;
    level(&mut p, &mut q, 2e-6 * unit);
    let brush = q.brushes(&p, 1e-5 * unit);
    let mut mats = Mesh::new();
    mats.mats = if a.mats.is_empty() { vec![String::new()] } else { a.mats.clone() };
    let map = (0..b.mats.len().max(1)).map(|i| mats.mat(b.mats.get(i).map_or("", |s| s.as_str()))).collect();
    let cloth = Cloth { a, b, sa: &sa, sb: &sb, map, turn: [ta, if op == Op::Subtract { -tb } else { tb }] };
    let run = |grow: f64| {
        let mut c = Solid { pos: q.pos.clone(), nrm: Vec::new(), half: q.half.clone() };
        if grow > 0.0 {
            c.swell(if op == Op::Intersect { -grow } else { grow });
        }
        let mut net = weave(&p, &c, op);
        let cut = net.live().filter(|t| net.hot[*t as usize]).count();
        trim(&mut net, &cloth, SHORT * unit);
        let touch = apart(&mut net);
        (net, cut, touch)
    };
    let grow = |on: bool| if on { 1e-5 * unit } else { 0.0 };
    let mut best = run(grow(brush));
    if best.2 > 0 {
        let other = run(grow(!brush));
        if other.2 < best.2 {
            best = other;
        }
    }
    let mesh = sew(&best.0, &cloth, crease);
    Ok(Done { mesh, cut: best.1, touch: best.2, seams: if rims { seams(&best.0, &cloth) } else { Vec::new() } })
}

pub fn wide(d: [P3; 2]) -> f64 {
    let c = dot(d[0], d[1]);
    engine_core_base::fm::atan2(crate::bool_net::len(cross(d[0], d[1])), c)
}
