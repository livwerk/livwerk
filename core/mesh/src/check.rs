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
            out.push("没有三角形".to_string());
        }
        if self.nan > 0 {
            out.push(format!("{} 个顶点的坐标是 NaN 或无穷:多半是除了零(半径、长度给了 0)", self.nan));
        }
        if self.degenerate > 0 {
            out.push(format!("{} 个三角形面积为零:焊点(weld)之后会去掉", self.degenerate));
        }
        if self.nonmanifold_edges > 0 {
            out.push(format!("{} 条边被三个以上的面共用:有重叠的面或内部隔板,加厚、细分、自动权重在这里不可靠", self.nonmanifold_edges));
        }
        if self.flipped_edges > 0 {
            out.push(format!("{} 条边两侧的面绕向相反:有面里外反了,画出来是黑的或看不见", self.flipped_edges));
        }
        if self.bad_normals > 0 {
            out.push(format!("{} 个角的法线朝里:重算法线(normals)", self.bad_normals));
        }
        if self.closed() && self.volume < 0.0 {
            out.push("整个里外反了(体积是负的):翻面(flip)".to_string());
        }
        if self.uv_degenerate > 0 {
            out.push(format!("{} 个三角形在 UV 上没有面积:贴图在这里拉成线,重展 UV", self.uv_degenerate));
        }
        if self.bad_weights > 0 {
            out.push(format!("{} 个顶点的蒙皮权重加起来不是 1:归一(rig.normalize)", self.bad_weights));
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
