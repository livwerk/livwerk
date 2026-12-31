use crate::decim::until;
use engine_core_mesh::v::*;
use std::collections::HashMap;

const PLENTY: usize = 60_000;
const EACH: usize = 24_000;

type Shape = (Vec<V3>, Vec<[u32; 3]>);

fn piece(pos: &[V3], tris: &[[u32; 3]], own: &[u32]) -> Shape {
    let mut at: HashMap<u32, u32> = HashMap::with_capacity(own.len());
    let mut out: Shape = (Vec::new(), Vec::with_capacity(own.len()));
    for t in own {
        out.1.push(tris[*t as usize].map(|v| *at.entry(v).or_insert_with(|| {
            out.0.push(pos[v as usize]);
            out.0.len() as u32 - 1
        })));
    }
    out
}

fn pass(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>, max_err: f32, off: f32) {
    let (lo, hi) = pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (vmin(a, *p), vmax(b, *p)));
    let (w, d) = ((hi[0] - lo[0]).max(1e-6), (hi[2] - lo[2]).max(1e-6));
    let side = (w * d / (tris.len() as f32 / EACH as f32)).sqrt().max(1e-6);
    let (nx, nz) = ((w / side).ceil() as usize + 1, (d / side).ceil() as usize + 1);
    let mut cells: Vec<Vec<u32>> = vec![Vec::new(); nx * nz];
    for (k, t) in tris.iter().enumerate() {
        let c = [0, 2].map(|a| ((t.iter().map(|v| pos[*v as usize][a]).sum::<f32>() / 3.0 - lo[a]) / side + off) as usize);
        cells[c[1].min(nz - 1) * nx + c[0].min(nx - 1)].push(k as u32);
    }
    cells.retain(|c| !c.is_empty());
    let made = crate::par::rows(cells.len() as u32, &|i| {
        let (mut p, mut t) = piece(pos, tris, &cells[i as usize]);
        until(&mut p, &mut t, 4, max_err, &|_| false, (40, 0));
        (p, t)
    });
    let mut same: HashMap<[u32; 3], u32> = HashMap::new();
    let mut out: Shape = Default::default();
    for (p, t) in made {
        let map: Vec<u32> = p.iter().map(|q| *same.entry(q.map(f32::to_bits)).or_insert_with(|| {
            out.0.push(*q);
            out.0.len() as u32 - 1
        })).collect();
        out.1.extend(t.iter().map(|x| x.map(|v| map[v as usize])));
    }
    (*pos, *tris) = out;
}

pub fn thin(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>, max_err: f32) {
    for (off, k) in [(0.0, 0.7), (0.5, 1.0)] {
        if tris.len() < PLENTY {
            break;
        }
        pass(pos, tris, max_err * k, off);
    }
    if tris.len() < PLENTY {
        until(pos, tris, 4, max_err, &|_| false, (100, 1));
    }
}
