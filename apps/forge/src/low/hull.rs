use super::melt::{self, size};
use super::stick::soup;
use engine_core_mesh::{Mesh, topo};
use engine_core_mesh::v::*;

const MANY: usize = 3000;

fn open(m: &Mesh) -> f32 {
    super::grid::shut(m).iter().filter(|s| !**s).count() as f32 / m.nt().max(1) as f32
}

pub fn thick(m: &Mesh) -> f32 {
    (2.0 * m.volume().abs() / m.area().max(1e-20)) as f32
}

pub fn most(m: &Mesh) -> f32 {
    let wide = size(m) * 0.06;
    if open(m) > 0.2 { wide } else { wide.min(thick(m) * 0.5) }
}

pub fn busy(m: &Mesh, off: f32) -> bool {
    let w = topo::weld(&m.pos, size(m) * 1e-6);
    topo::components(&m.idx, &w.class, w.n).1 >= super::sparse::MANY || m.nt() >= MANY && open(m) < 0.2 && thick(m) < off * 3.5
}

pub fn hull(m: &Mesh, off: f32) -> Option<Mesh> {
    if m.nt() < MANY || open(m) > 0.2 {
        return None;
    }
    let r = thick(m);
    if r > off * 3.5 {
        return None;
    }
    let e = r * 0.5;
    let direct = melt::core(m).melt(e).len();
    let (lo, hi) = m.bounds();
    let long = (0..3).map(|k| hi[k] - lo[k]).fold(0f32, f32::max);
    let grid = (long / (r * 0.6)).ceil().clamp(32.0, 512.0);
    let d = (r * 2.5).max(long / grid * 1.5);
    let w = crate::remesh::puff(&soup(m), &crate::remesh::Opts { grid: grid as u32, offset: d * grid / long, skin: 0.03 });
    let mut up = vec![[0f32; 3]; w.pos.len()];
    for t in &w.tris {
        let p = t.map(|v| w.pos[v as usize]);
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        t.iter().for_each(|v| up[*v as usize] = add(up[*v as usize], n));
    }
    let pos: Vec<V3> = w.pos.iter().zip(&up).map(|(p, n)| madd(*p, norm(*n), -d)).collect();
    let skin = crate::unwrap::from_positions(&pos, &w.tris, "", melt::CREASE);
    if skin.nt() == 0 || shrunk(m, &skin, r) {
        return None;
    }
    let c = melt::core(&skin);
    (c.melt(e).len() * 2 < direct).then(|| c.mesh(&c.melt(off * 0.1)))
}

pub fn shrunk(hi: &Mesh, low: &Mesh, e: f32) -> bool {
    if low.nt() == 0 {
        return true;
    }
    let ((a, b), (c, d)) = (hi.bounds(), low.bounds());
    (0..3).any(|k| (a[k] - c[k]).abs().max((b[k] - d[k]).abs()) > e * 3.0 + size(hi) * 0.01)
}
