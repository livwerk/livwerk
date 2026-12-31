use engine_core_mesh::Mesh;

pub const BACK_PPM: f64 = 1000.0;

pub fn levels(m: &Mesh, verts: &[usize], idx: &[u32], method: &str) -> Vec<(Vec<u32>, f32)> {
    let swap = |ix: &[u32]| -> Vec<u32> { ix.chunks_exact(3).flat_map(|t| [t[0], t[2], t[1]]).collect() };
    let pos: Vec<[f32; 3]> = verts.iter().map(|v| m.pos[*v]).collect();
    let nrm: Vec<[f32; 3]> = verts.iter().map(|v| m.nrm[*v]).collect();
    let uv: Vec<[f32; 2]> = verts.iter().map(|v| m.uv[*v]).collect();
    let eng = swap(idx);
    let out = if method == "terrain" {
        terrain(&pos, &eng)
    } else if method == "native" {
        engine_assets::lod::chain(&pos, &nrm, &uv, &eng)
    } else {
        let l = engine_assets::lod::chain_rust(&pos, &nrm, &uv, &eng);
        if l.is_empty() {
            return Vec::new();
        }
        let gate = engine_assets::lod_vis::Gate::new(&pos, &eng);
        l.into_iter().take_while(|(ix, _)| gate.back_ppm(&pos, ix) <= BACK_PPM).collect()
    };
    out.into_iter().map(|(ix, e)| (swap(&ix), e)).collect()
}

fn boundary(ix: &[u32]) -> Vec<[u32; 2]> {
    let mut edges = Vec::with_capacity(ix.len());
    for t in ix.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            edges.push([a.min(b), a.max(b)]);
        }
    }
    edges.sort_unstable();
    edges.chunk_by(|a, b| a == b).filter(|s| s.len() != 2).map(|s| s[0]).collect()
}

fn terrain(pos: &[[f32; 3]], ix: &[u32]) -> Vec<(Vec<u32>, f32)> {
    use engine_core_mesh::simplify::{Opts, simplify};
    let mut out = Vec::new();
    if ix.len() / 3 < engine_assets::lod::MIN_TRIANGLES {
        return out;
    }
    let border = boundary(ix);
    let mut locked = vec![false; pos.len()];
    for i in border.iter().flatten() {
        locked[*i as usize] = true;
    }
    let mut points = pos.to_vec();
    let mut tris: Vec<_> = ix.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    let mut error = 0.0;
    for _ in 0..engine_assets::lod::MAX_LEVELS {
        let before = tris.len();
        if before < 512 { break; }
        let opts = Opts { target: before / 2, endpoints: true, locked: locked.clone(), keep_vertices: true, ..Default::default() };
        let stats = simplify(&mut points, &mut tris, &opts);
        if tris.is_empty() || tris.len() * 20 > before * 17 { break; }
        let flat: Vec<_> = tris.iter().flatten().copied().collect();
        if boundary(&flat) != border { break; }
        error += stats.error;
        out.push((flat, error));
    }
    out
}
