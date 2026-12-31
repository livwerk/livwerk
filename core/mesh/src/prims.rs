use crate::mesh::{Mb, Mesh};
use crate::v::*;
use engine_core_base::fm;

fn ring(i: u32, n: u32) -> (f32, f32) {
    let a = 2.0 * fm::PIF * (i % n) as f32 / n as f32;
    (fm::cosf(a), fm::sinf(a))
}

const FACES: [(V3, V3, V3); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
    ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
    ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
    ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
    ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
];

fn along(h: V3, d: V3) -> f32 {
    fm::absf(dot(h, d))
}

pub fn boxy(mat: &str, size: V3, bevel: f32, segs: u32) -> Mesh {
    let mut m = Mesh::new();
    let mut mb = Mb::new(&mut m, mat);
    let h = mul(size, 0.5);
    let r = fm::maxf(0.0, fm::minf(bevel, fm::minf(h[0], fm::minf(h[1], h[2]))));
    let segs = if r > 0.0 { segs.max(1) } else { 0 };
    for (n, u, v) in FACES {
        let (hu, hv, hn) = (along(h, u), along(h, v), along(h, n));
        let nodes = |half: f32| -> Vec<(f32, f32)> {
            let mut out = Vec::new();
            for k in 0..=segs {
                out.push((-(half - r), if segs == 0 { 0.0 } else { -fm::tanf(fm::PIF / 4.0 * (segs - k) as f32 / segs as f32) }));
            }
            for k in 0..=segs {
                out.push((half - r, if segs == 0 { 0.0 } else { fm::tanf(fm::PIF / 4.0 * k as f32 / segs as f32) }));
            }
            out
        };
        let (nu, nv) = (nodes(hu), nodes(hv));
        let base = mb.m.nv() as u32;
        for &(cv, dv) in &nv {
            for &(cu, du) in &nu {
                let dir = norm(add(add(mul(u, du), mul(v, dv)), n));
                let p = add(add(add(mul(u, cu), mul(v, cv)), mul(n, hn - r)), mul(dir, r));
                mb.v(p, dir, [dot(p, u) + hu, dot(p, v) + hv]);
            }
        }
        mb.grid(base, nu.len() as u32, nv.len() as u32, false);
    }
    m
}

pub fn plane(mat: &str, w: f32, d: f32, nx: u32, nz: u32) -> Mesh {
    let mut m = Mesh::new();
    let mut mb = Mb::new(&mut m, mat);
    let (nx, nz) = (nx.max(1), nz.max(1));
    for j in 0..=nz {
        for i in 0..=nx {
            let (x, z) = (w * (i as f32 / nx as f32 - 0.5), d * (0.5 - j as f32 / nz as f32));
            mb.v([x, 0.0, z], Y, [x + w * 0.5, d * 0.5 - z]);
        }
    }
    mb.grid(0, nx + 1, nz + 1, false);
    m
}

pub fn sphere(mat: &str, r: V3, segs: u32, rings: u32) -> Mesh {
    let mut m = Mesh::new();
    let mut mb = Mb::new(&mut m, mat);
    let (segs, rings) = (segs.max(3), rings.max(2));
    for j in 0..=rings {
        let t = fm::PIF * j as f32 / rings as f32;
        let (st, ct) = if j == 0 { (0.0, 1.0) } else if j == rings { (0.0, -1.0) } else { (fm::sinf(t), fm::cosf(t)) };
        for i in 0..=segs {
            let (c, s) = ring(i, segs);
            let d = [st * c, ct, st * s];
            let p = [d[0] * r[0], d[1] * r[1], d[2] * r[2]];
            let n = norm_or([d[0] / r[0], d[1] / r[1], d[2] / r[2]], Y);
            mb.v(p, n, [i as f32 / segs as f32, j as f32 / rings as f32]);
        }
    }
    mb.grid(0, segs + 1, rings + 1, false);
    m
}

fn disc(mb: &mut Mb, y: f32, r: f32, segs: u32, up: bool) {
    let n = if up { Y } else { [0.0, -1.0, 0.0] };
    let c = mb.v([0.0, y, 0.0], n, [r, r]);
    let base = mb.m.nv() as u32;
    for i in 0..=segs {
        let (cs, sn) = ring(i, segs);
        mb.v([r * cs, y, r * sn], n, [r + r * cs, if up { r - r * sn } else { r + r * sn }]);
    }
    for i in 0..segs {
        mb.tri_o(c, base + i, base + i + 1, n);
    }
}

pub fn cylinder(mat: &str, r0: f32, r1: f32, h: f32, segs: u32, caps: (bool, bool)) -> Mesh {
    let mut m = Mesh::new();
    let mut mb = Mb::new(&mut m, mat);
    let segs = segs.max(3);
    let slant = fm::sqrtf(h * h + (r0 - r1) * (r0 - r1));
    let round = 2.0 * fm::PIF * fm::maxf(r0, r1);
    for (j, (r, y)) in [(r1, h * 0.5), (r0, -h * 0.5)].into_iter().enumerate() {
        for i in 0..=segs {
            let (c, s) = ring(i, segs);
            mb.v([r * c, y, r * s], norm_or([h * c, r0 - r1, h * s], Y), [round * i as f32 / segs as f32, slant * j as f32]);
        }
    }
    mb.grid(0, segs + 1, 2, false);
    if caps.0 && r0 > 0.0 {
        disc(&mut mb, -h * 0.5, r0, segs, false);
    }
    if caps.1 && r1 > 0.0 {
        disc(&mut mb, h * 0.5, r1, segs, true);
    }
    m
}

pub fn capsule(mat: &str, r: f32, h: f32, segs: u32, rings: u32) -> Mesh {
    let mut m = Mesh::new();
    let mut mb = Mb::new(&mut m, mat);
    let (segs, rings) = (segs.max(3), rings.max(1));
    let half = fm::maxf(0.0, h * 0.5 - r);
    let quarter = fm::PIF * 0.5 * r;
    let rows = 2 * (rings + 1);
    for j in 0..rows {
        let top = j <= rings;
        let k = if top { j } else { j - 1 };
        let t = fm::PIF * 0.5 * k as f32 / rings as f32;
        let (st, ct) = if k == 0 { (0.0, 1.0) } else if k == 2 * rings { (0.0, -1.0) } else if k == rings { (1.0, 0.0) } else { (fm::sinf(t), fm::cosf(t)) };
        let v = quarter * k as f32 / rings as f32 + if top { 0.0 } else { 2.0 * half };
        for i in 0..=segs {
            let (c, s) = ring(i, segs);
            let d = [st * c, ct, st * s];
            mb.v([d[0] * r, d[1] * r + if top { half } else { -half }, d[2] * r], d, [2.0 * fm::PIF * r * i as f32 / segs as f32, v]);
        }
    }
    mb.grid(0, segs + 1, rows, false);
    m
}

pub fn torus(mat: &str, big: f32, small: f32, segs: u32, sides: u32) -> Mesh {
    let mut m = Mesh::new();
    let mut mb = Mb::new(&mut m, mat);
    let (segs, sides) = (segs.max(3), sides.max(3));
    for j in 0..=sides {
        let (ct, st) = ring(j, sides);
        for i in 0..=segs {
            let (c, s) = ring(i, segs);
            let n = [ct * c, st, ct * s];
            mb.v([(big + small * ct) * c, small * st, (big + small * ct) * s], n, [i as f32 / segs as f32, j as f32 / sides as f32]);
        }
    }
    mb.grid(0, segs + 1, sides + 1, false);
    m
}
