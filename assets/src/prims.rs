use crate::model::{Material, MeshPart, Model, Node};
use glam::{Quat, Vec3};

pub const SHAPES: [&str; 4] = ["box", "sphere", "cylinder", "plane"];

#[derive(Default)]
struct Mesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Mesh {
    fn vertex(&mut self, p: Vec3, n: Vec3, uv: [f32; 2]) -> u32 {
        self.positions.push(p.to_array());
        self.normals.push(n.normalize_or(Vec3::Y).to_array());
        self.uvs.push(uv);
        self.positions.len() as u32 - 1
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| Vec3::from(self.positions[i as usize]);
        let n = |i: u32| Vec3::from(self.normals[i as usize]);
        let face = (p(b) - p(a)).cross(p(c) - p(a));
        if face.length_squared() <= 0.0 {
            return;
        }
        if face.dot(n(a) + n(b) + n(c)) >= 0.0 { self.indices.extend([a, b, c]) } else { self.indices.extend([a, c, b]) }
    }

    fn patch(&mut self, n: u32, o: Vec3, u: Vec3, v: Vec3, shape: &dyn Fn(Vec3) -> (Vec3, Vec3)) {
        let base = self.positions.len() as u32;
        for j in 0..=n {
            for i in 0..=n {
                let (s, t) = (i as f32 / n as f32, j as f32 / n as f32);
                let (p, nr) = shape(o + u * s + v * t);
                self.vertex(p, nr, [s, t]);
            }
        }
        let at = |i: u32, j: u32| base + j * (n + 1) + i;
        for j in 0..n {
            for i in 0..n {
                self.tri(at(i, j), at(i + 1, j), at(i + 1, j + 1));
                self.tri(at(i, j), at(i + 1, j + 1), at(i, j + 1));
            }
        }
    }

    fn cube(&mut self, n: u32, shape: &dyn Fn(Vec3) -> (Vec3, Vec3)) {
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for a in 0..3 {
            for sign in [1.0f32, -1.0] {
                let (u, v) = (axes[(a + 1) % 3], axes[(a + 2) % 3]);
                self.patch(n, axes[a] * sign - u - v, u * 2.0, v * 2.0, shape);
            }
        }
    }
}

const ARC: [(f32, f32); 7] = [(1.0, 0.0), (0.965_925_8, 0.258_819_04), (0.866_025_4, 0.5), (0.707_106_77, 0.707_106_77), (0.5, 0.866_025_4), (0.258_819_04, 0.965_925_8), (0.0, 1.0)];

fn circle(k: u32) -> (f32, f32) {
    let (q, r) = ((k / 6) % 4, (k % 6) as usize);
    let (c, s) = ARC[r];
    match q {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

pub fn shape(kind: &str, size: [f32; 3], color: [f32; 4]) -> Result<Model, String> {
    if let Some(bad) = size.iter().find(|x| !(x.is_finite() && **x > 0.0)) {
        return Err(format!("size 的三个数都要是正的有限数(米),给的里面有 {bad}"));
    }
    let h = Vec3::from(size) * 0.5;
    let mut m = Mesh::default();
    match kind {
        "box" => {
            let axes = [Vec3::X, Vec3::Y, Vec3::Z];
            for a in 0..3 {
                for sign in [1.0f32, -1.0] {
                    let (n, u, v) = (axes[a] * sign, axes[(a + 1) % 3], axes[(a + 2) % 3]);
                    m.patch(1, n - u - v, u * 2.0, v * 2.0, &|p| (p * h, n));
                }
            }
        }
        "sphere" => m.cube(8, &|p| {
            let d = p.normalize();
            (d * h, d / h)
        }),
        "cylinder" => {
            for k in 0..24 {
                let ((c0, s0), (c1, s1)) = (circle(k), circle(k + 1));
                let (n0, n1) = (Vec3::new(c0 / h.x, 0.0, s0 / h.z), Vec3::new(c1 / h.x, 0.0, s1 / h.z));
                let side = [(c0, -1.0, s0, n0, 0.0), (c1, -1.0, s1, n1, 1.0), (c1, 1.0, s1, n1, 1.0), (c0, 1.0, s0, n0, 0.0)].map(|(c, y, s, n, du)| m.vertex(Vec3::new(c, y, s) * h, n, [(k as f32 + du) / 24.0, 0.5 - y * 0.5]));
                m.tri(side[0], side[1], side[2]);
                m.tri(side[0], side[2], side[3]);
                for y in [1.0f32, -1.0] {
                    let n = Vec3::Y * y;
                    let cap = [(0.0, 0.0), (c0, s0), (c1, s1)].map(|(c, s)| m.vertex(Vec3::new(c, y, s) * h, n, [0.5 + c * 0.5, 0.5 + s * 0.5]));
                    m.tri(cap[0], cap[1], cap[2]);
                }
            }
        }
        "plane" => m.patch(1, Vec3::new(-1.0, 0.0, -1.0), Vec3::X * 2.0, Vec3::Z * 2.0, &|p| (p * Vec3::new(h.x, 0.0, h.z), Vec3::Y)),
        _ => return Err(format!("不认识的形状 {kind:?}(有:{})", SHAPES.join("、"))),
    }
    let n = m.positions.len();
    let node = Node { name: kind.to_string(), parent: -1, t: Vec3::ZERO, r: Quat::IDENTITY, s: Vec3::ONE };
    let part = MeshPart { name: kind.to_string(), node: 0, material: 0, skin: -1, positions: m.positions, normals: m.normals, uvs: m.uvs, joints: vec![[0; 4]; n], weights: vec![[1.0, 0.0, 0.0, 0.0]; n], indices: m.indices, morphs: Vec::new(), morph_default: Vec::new(), dirs: Vec::new(), colors: Vec::new() };
    let mut model = Model::new(vec![node], vec![part]);
    let sheer = color[3] < 1.0;
    model.materials = vec![Material { name: "object".to_string(), base_color: color, double_sided: sheer && kind == "plane", alpha_mode: if sheer { "BLEND" } else { "OPAQUE" }.to_string(), ..Default::default() }];
    Ok(model)
}
