use crate::scenery::{StaticMesh, VERTEX_BYTES};

pub const TRIANGLES: usize = 124;
pub const WORDS: usize = 16;

#[derive(Clone, Copy, Debug, Default)]
pub struct Ball {
    pub c: [f32; 3],
    pub r: f32,
    pub error: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Cluster {
    pub ball: Ball,
    pub own: Ball,
    pub finer: Option<Ball>,
    pub first: u32,
    pub count: u32,
}

#[derive(Default)]
pub struct Clusters {
    pub indices: Vec<u32>,
    pub list: Vec<Cluster>,
    pub finest: u32,
}

impl Cluster {
    pub fn words(&self, base: u32) -> [u32; WORDS] {
        let f = self.finer.unwrap_or(Ball { c: self.own.c, r: 0.0, error: -1.0 });
        let v = |b: &Ball| [b.c[0], b.c[1], b.c[2], b.r].map(f32::to_bits);
        let (a, b, c) = (v(&self.ball), v(&self.own), v(&f));
        [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3], c[0], c[1], c[2], c[3], self.own.error.to_bits(), f.error.to_bits(), base + self.first, self.count]
    }
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

#[cfg(not(target_arch = "wasm32"))]
pub fn build(m: &StaticMesh) -> Clusters {
    use meshopt::clusterlod::{ClodMesh, clod_build, clod_default_config};
    use meshopt::{SimplifyVertex, VertexDataAdapter};
    let raw = m.vertex_bytes();
    let n = raw.len() / VERTEX_BYTES;
    if m.indices().is_empty() {
        return Clusters::default();
    }
    let positions: Vec<f32> = raw.chunks_exact(VERTEX_BYTES).flat_map(|v| [0, 4, 8].map(|k| f32_at(v, k))).collect();
    let attrs: Vec<f32> = raw.chunks_exact(VERTEX_BYTES).flat_map(|v| {
        let s = |k: usize| i16::from_le_bytes([v[k], v[k + 1]]) as f32 / 32767.0;
        [s(12), s(14), s(16), f32_at(v, 20), f32_at(v, 24)]
    }).collect();
    let Ok(adapter) = VertexDataAdapter::new(meshopt::typed_to_bytes(&positions), 12, 0) else { return Clusters::default() };
    let remap = meshopt::generate_position_remap(&adapter);
    let mut copies = vec![0u32; n];
    remap.iter().for_each(|r| copies[*r as usize] += 1);
    let guard: Vec<SimplifyVertex> = (0..n).map(|i| if copies[remap[i] as usize] > 1 { SimplifyVertex::Protect } else { SimplifyVertex::None }).collect();
    let mut mesh = ClodMesh::new(m.indices(), &adapter);
    mesh.vertex_attributes = &attrs;
    mesh.vertex_attributes_stride = 20;
    mesh.attribute_weights = &[0.5, 0.5, 0.5, 2.0, 2.0];
    mesh.vertex_lock = Some(&guard);
    let config = clod_default_config(TRIANGLES);
    let (mut out, mut groups) = (Clusters::default(), Vec::<Ball>::new());
    let ball = |b: &meshopt::clusterlod::ClodBounds| Ball { c: b.center, r: b.radius, error: b.error };
    clod_build(config, &mesh, |group, clusters| {
        let own = ball(&group.simplified);
        for c in clusters {
            let first = out.indices.len() as u32;
            out.indices.extend_from_slice(c.indices);
            out.finest += (c.refined < 0) as u32;
            out.list.push(Cluster { ball: ball(&c.bounds), own, finer: (c.refined >= 0).then(|| groups[c.refined as usize]), first, count: c.indices.len() as u32 });
        }
        groups.push(own);
        groups.len() as i32 - 1
    });
    out
}

#[cfg(target_arch = "wasm32")]
pub fn build(_: &StaticMesh) -> Clusters {
    Clusters::default()
}
