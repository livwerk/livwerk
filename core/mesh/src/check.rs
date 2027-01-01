use crate::mesh::Mesh;
use crate::topo;
use crate::v::*;
use engine_core_base::fm;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub verts: usize,
    pub tris: usize,
    pub positions: usize,
    pub components: usize,
    pub min: V3,
    pub max: V3,
    pub area: f64,
    pub volume: f64,
    pub degenerate: usize,
    pub boundary_edges: usize,
    pub nonmanifold_edges: usize,
    pub flipped_edges: usize,
    pub bad_normals: usize,
    pub nan: usize,
    pub uv_min: V2,
    pub uv_max: V2,
    pub uv_degenerate: usize,
    pub bad_weights: usize,
}

impl Report {
    pub fn closed(&self) -> bool {
        self.tris > 0 && self.boundary_edges == 0 && self.nonmanifold_edges == 0 && self.flipped_edges == 0
    }
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.tris == 0 {
            out.push("The mesh contains no triangles.".to_string());
        }
        if self.nan > 0 {
            out.push(format!("Vertices with NaN or infinite coordinates: {}. Check for division by zero, especially a zero radius or length.", self.nan));
        }
        if self.degenerate > 0 {
            out.push(format!("Zero-area triangles: {}. Weld coincident vertices to remove them.", self.degenerate));
        }
        if self.nonmanifold_edges > 0 {
            out.push(format!("Edges shared by three or more faces: {}. Remove overlapping faces or internal partitions before thickening, subdividing or computing skin weights.", self.nonmanifold_edges));
        }
        if self.flipped_edges > 0 {
            out.push(format!("Edges with inconsistent winding: {}. Reverse the affected faces to prevent dark or invisible surfaces.", self.flipped_edges));
        }
        if self.bad_normals > 0 {
            out.push(format!("Inward-facing corner normals: {}. Recalculate the normals.", self.bad_normals));
        }
        if self.closed() && self.volume < 0.0 {
            out.push("The mesh is inside out (negative volume). Reverse the winding of all faces.".to_string());
        }
        if self.uv_degenerate > 0 {
            out.push(format!("Triangles with zero UV area: {}. Unwrap the UVs again to avoid streaks in the texture.", self.uv_degenerate));
        }
        if self.bad_weights > 0 {
            out.push(format!("Vertices whose skin weights do not add up to 1: {}. Normalize with rig.normalize.", self.bad_weights));
        }
        out
    }
}

pub fn check(m: &Mesh, tol: f32) -> Report {
    let w = topo::weld(&m.pos, tol);
    let hs = topo::halves(&m.idx, &w.class);
    let es = topo::edge_stats(&hs);
    let (_, components) = topo::components(&m.idx, &w.class, w.n);
    let (min, max) = m.bounds();
    let mut r = Report { verts: m.nv(), tris: m.nt(), positions: w.n, components, min, max, area: m.area(), volume: m.volume(), boundary_edges: es.boundary, nonmanifold_edges: es.nonmanifold, flipped_edges: es.flipped, ..Report::default() };
    r.nan = (0..m.nv()).filter(|&v| m.pos[v].iter().chain(&m.nrm[v]).chain(&m.uv[v]).any(|x| !x.is_finite())).count();
    if let Some(&first) = m.uv.first() {
        (r.uv_min, r.uv_max) = m.uv.iter().fold((first, first), |(lo, hi), u| ([fm::minf(lo[0], u[0]), fm::minf(lo[1], u[1])], [fm::maxf(hi[0], u[0]), fm::maxf(hi[1], u[1])]));
    }
    let scale = len(sub(max, min));
    let tiny = (scale * 1e-7) * (scale * 1e-7);
    for t in 0..m.nt() {
        let n = m.face_normal(t);
        let [a, b, c] = m.tri(t);
        if len(n) <= tiny || w.class[a] == w.class[b] || w.class[b] == w.class[c] || w.class[a] == w.class[c] {
            r.degenerate += 1;
            continue;
        }
        r.bad_normals += [a, b, c].iter().filter(|&&v| dot(m.nrm[v], n) < 0.0).count();
        let (ua, ub, uc) = (m.uv[a], m.uv[b], m.uv[c]);
        let uv_area = (ub[0] - ua[0]) * (uc[1] - ua[1]) - (ub[1] - ua[1]) * (uc[0] - ua[0]);
        if uv_area == 0.0 {
            r.uv_degenerate += 1;
        }
    }
    if m.skinned() {
        r.bad_weights = m.weights.iter().filter(|w| fm::absf(w[0] + w[1] + w[2] + w[3] - 1.0) > 1e-3).count();
    }
    r
}
