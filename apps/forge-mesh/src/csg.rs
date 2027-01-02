use crate::bool_class::Op;
use crate::bool_sure::{Seam, sure};
use crate::csg_rim::{Rim, Tool, tools};
use crate::fillet::{Ground, along, chains};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, Xf};

#[derive(Clone)]
pub struct Ask {
    pub op: Op,
    pub round: f32,
    pub chamfer: f32,
    pub arcs: usize,
    pub skin: String,
    pub tile: [f32; 2],
    pub crease: Option<f32>,
}

#[derive(Default)]
pub struct Told {
    pub cut: usize,
    pub touch: usize,
    pub rims: usize,
    pub missed: Vec<usize>,
}

pub enum Fail {
    Open(usize, V3),
    Rim(V3),
}

fn batches<'a>(tools: impl Iterator<Item = &'a Mesh>, gap: f32) -> Vec<Vec<usize>> {
    let at: Vec<(V3, V3)> = tools.map(|m| m.bounds()).collect();
    let mut out: Vec<Vec<usize>> = Vec::new();
    for i in 0..at.len() {
        let free = |l: &Vec<usize>| l.iter().all(|j| (0..3).any(|k| at[i].0[k] > at[*j].1[k] + gap || at[*j].0[k] > at[i].1[k] + gap));
        match out.iter_mut().find(|l| free(l)) {
            Some(l) => l.push(i),
            None => out.push(vec![i]),
        }
    }
    out
}

pub fn wear(acc: &mut Mesh, made: &[Tool], crease: Option<f32>) -> Result<usize, V3> {
    let mut touch = 0;
    for (op, cut) in [(Op::Subtract, true), (Op::Union, false)] {
        let same: Vec<&Mesh> = made.iter().filter(|t| t.cut == cut).map(|t| &t.mesh).collect();
        for l in batches(same.iter().copied(), 1e-3) {
            let mut b = Mesh::new();
            l.iter().for_each(|i| b.append(same[*i], Xf::ID));
            let r = sure(acc, &b, op, crease, false).map_err(|(_, at)| at)?;
            *acc = r.mesh;
            touch += r.touch;
        }
    }
    Ok(touch)
}

fn bowed(m: &Mesh, seams: &[Vec<Seam>], size: f32) -> bool {
    let all = crate::ray::Bvh::build(&(0..m.nt()).map(|t| m.tri_pos(t)).collect::<Vec<_>>());
    let run = |s: &Seam| (size as f64 / engine_core_base::fm::tan(crate::bool_sure::wide(s.d) * 0.5)).min(size as f64 * 3.0);
    seams.iter().flatten().step_by(3).any(|s| { let r = run(s); s.d.iter().any(|d| { let p = [0, 1, 2].map(|k| (s.p[k] + d[k] * r) as f32); all.nearest(p, size).is_none_or(|h| dist(h.1, p) > size * 0.06) }) })
}

fn rolled(m: &Mesh, seams: &[Vec<Seam>], ask: &Ask) -> Option<Vec<Tool>> {
    let cell = |p: V3| p.map(|x| (x * 2e4).round() as i64);
    let own: std::collections::HashSet<[i64; 3]> = seams.iter().flatten().flat_map(|s| { let c = cell(s.p.map(|x| x as f32)); (0..27).map(move |k| [c[0] + k % 3 - 1, c[1] + k / 3 % 3 - 1, c[2] + k / 9 - 1]) }).collect();
    let g = Ground::new(m);
    let l: Vec<_> = chains(&g, 12.0).into_iter().filter(|c| c.p.iter().filter(|p| own.contains(&cell(**p))).count() * 10 > c.p.len() * 8).collect();
    let mut out = Vec::new();
    for c in &l {
        out.extend(along(&g, c, &[ask.round], ask.tile, &ask.skin).ok()?);
    }
    (!out.is_empty()).then_some(out)
}

pub fn run(a: &Mesh, with: &[Mesh], ask: &Ask) -> Result<(Mesh, Told), Fail> {
    let size = ask.round.max(ask.chamfer);
    let mut told = Told::default();
    let mut acc = a.clone();
    let mut first = true;
    for l in if ask.op == Op::Intersect { (0..with.len()).map(|i| vec![i]).collect() } else { batches(with.iter(), size * 2.5 + 1e-3) } {
        let mut b = Mesh::new();
        l.iter().for_each(|i| b.append(&with[*i], Xf::ID));
        let d = sure(&acc, &b, ask.op, ask.crease, size > 0.0).map_err(|(own, at)| {
            let who = if own { 0 } else { l.iter().find(|i| crate::bool_solid::solid(&with[**i]).is_err()).map_or(1, |i| i + 1) };
            Fail::Open(if own && !first { 1 } else { who }, at)
        })?;
        first = false;
        let ((lo, hi), was) = (acc.bounds(), acc.volume());
        let idle = d.cut == 0 && match ask.op { Op::Union => d.mesh.nt() == acc.nt() + b.nt(), Op::Subtract => (d.mesh.volume() - was).abs() <= was.abs() * 1e-9, Op::Intersect => false };
        told.missed.extend(l.iter().filter(|i| ask.op != Op::Intersect && (idle || { let (a, b) = with[**i].bounds(); (0..3).any(|k| a[k] > hi[k] || b[k] < lo[k]) })));
        told.cut += d.cut;
        told.touch += d.touch;
        acc = d.mesh;
        if size <= 0.0 || d.seams.is_empty() {
            continue;
        }
        let rim = Rim { size: size as f64, arcs: ask.arcs, tile: ask.tile };
        let made = match (ask.round > 0.0 && bowed(&acc, &d.seams, size)).then(|| rolled(&acc, &d.seams, ask)).flatten() {
            Some(l) => l,
            None => match tools(d.seams.clone(), ask.round > 0.0, &rim, &ask.skin) {
                Ok(l) => l,
                Err(p) => (ask.round > 0.0).then(|| rolled(&acc, &d.seams, ask)).flatten().ok_or(Fail::Rim(p.map(|x| x as f32)))?,
            },
        };
        told.rims += made.len();
        told.touch += wear(&mut acc, &made, ask.crease).map_err(Fail::Rim)?;
    }
    if ask.op == Op::Union && !told.missed.is_empty() {
        let w = crate::solid::joined(&acc.pos);
        if engine_core_mesh::topo::components(&acc.idx, &w.class, w.n).1 == 1 {
            told.missed.clear();
        }
    }
    Ok((acc, told))
}
