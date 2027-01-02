use engine_core_base::fm;
use engine_core_mesh::noise::hash3;

pub fn h01(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    (hash3(x, y, z, seed) >> 8) as f32 / 16_777_216.0
}

pub fn sm(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn wrap(i: i32, n: i32) -> i32 {
    if (0..n).contains(&i) { i } else { i.rem_euclid(n) }
}

fn grad(ix: i32, iy: i32, nx: i32, ny: i32, seed: u32, dx: f32, dy: f32) -> f32 {
    let h = hash3(wrap(ix, nx), wrap(iy, ny), 91, seed) & 15;
    const C: [f32; 16] = [1.0, 0.92388, 0.707107, 0.382683, 0.0, -0.382683, -0.707107, -0.92388, -1.0, -0.92388, -0.707107, -0.382683, 0.0, 0.382683, 0.707107, 0.92388];
    C[h as usize] * dx + C[(h as usize + 12) & 15] * dy
}

pub fn perlin(u: f32, v: f32, n: [i32; 2], seed: u32) -> f32 {
    let (x, y) = (u * n[0] as f32, v * n[1] as f32);
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy, dx, dy) = (fx as i32, fy as i32, x - fx, y - fy);
    let f = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (a, b) = (f(dx), f(dy));
    let g = |i: i32, j: i32| grad(ix + i, iy + j, n[0], n[1], seed, dx - i as f32, dy - j as f32);
    let (p, q) = (g(0, 0) + (g(1, 0) - g(0, 0)) * a, g(0, 1) + (g(1, 1) - g(0, 1)) * a);
    (p + (q - p) * b) * 1.4
}

pub fn fbm(u: f32, v: f32, n: [i32; 2], oct: u32, gain: f32, seed: u32) -> f32 {
    let (mut s, mut a, mut w, mut m) = (0.0, 1.0, 0.0, n);
    for o in 0..oct {
        s += a * perlin(u, v, m, seed.wrapping_add(o * 7919));
        w += a;
        a *= gain;
        m = [m[0] * 2, m[1] * 2];
    }
    s / w
}

pub struct Cell {
    pub f1: f32,
    pub f2: f32,
    pub id: f32,
    pub dx: f32,
    pub dy: f32,
}

pub fn cells(u: f32, v: f32, n: [i32; 2], jitter: f32, seed: u32) -> Cell {
    let (x, y) = (u * n[0] as f32, v * n[1] as f32);
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let mut c = Cell { f1: 9.0, f2: 9.0, id: 0.0, dx: 0.0, dy: 0.0 };
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (ix + i, iy + j);
            let (kx, ky) = (wrap(cx, n[0]), wrap(cy, n[1]));
            let (px, py) = (cx as f32 + 0.5 + (h01(kx, ky, 1, seed) - 0.5) * jitter, cy as f32 + 0.5 + (h01(kx, ky, 2, seed) - 0.5) * jitter);
            let (dx, dy) = (x - px, y - py);
            let d = fm::sqrtf(dx * dx + dy * dy);
            if d < c.f1 {
                (c.f2, c.f1, c.id, c.dx, c.dy) = (c.f1, d, h01(kx, ky, 3, seed), dx, dy);
            } else if d < c.f2 {
                c.f2 = d;
            }
        }
    }
    c
}
