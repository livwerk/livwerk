use crate::ray::Bvh;
use crate::rig::Rig;
use crate::rt_feat::Segs;
use crate::rt_field::Cons;
use crate::{carry, rt_clean, rt_extract, rt_feat, rt_field, rt_finish, rt_sym};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals, topo};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct Opts {
    pub faces: u32,
    pub edge: f32,
    pub sharp: f32,
    pub mats: bool,
    pub bones: f32,
    pub iters: u32,
    pub subdivide: bool,
    pub relax: u32,
    pub seed: u64,
    pub sym: Option<usize>,
    pub dump: String,
    pub consistent: bool,
    pub smooth: f32,
    pub cones: bool,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { faces: 4000, edge: 0.0, sharp: 40.0, mats: true, bones: 2.0, iters: 8, subdivide: false, relax: 4, seed: 0, sym: None, dump: String::new(), consistent: true, smooth: 0.0, cones: false }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub edge: f32,
    pub samples: usize,
    pub levels: usize,
    pub sizes: Vec<usize>,
    pub crease_verts: usize,
    pub corners: usize,
    pub corner_kinds: [usize; 3],
    pub polys: [usize; 4],
    pub paired: usize,
    pub dropped: usize,
    pub filled: usize,
    pub tris_left: usize,
    pub pinches: usize,
    pub p_sing: [usize; 3],
    pub p_left: [usize; 5],
    pub turned: usize,
    pub collapsed: usize,
    pub unstacked: usize,
    pub o_sing: usize,
    pub g_valence: [usize; 4],
    pub ms: Vec<(&'static str, f64)>,
}

fn rot_index(a: V3, b: V3, nb: V3) -> i32 {
    let c = [b, cross(nb, b), mul(b, -1.0), mul(cross(nb, b), -1.0)];
    (0..4).max_by(|i, j| dot(a, c[*i]).total_cmp(&dot(a, c[*j]))).unwrap_or(0) as i32
}

fn orientation_singularities(n: &[V3], o: &[V3], tris: &[[u32; 3]]) -> usize {
    tris.iter()
        .filter(|t| {
            let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let mut d = o[a];
            for (x, y) in [(a, b), (b, c), (c, a)] {
                let _ = x;
                let k = rot_index(d, o[y], n[y]);
                let cand = [o[y], cross(n[y], o[y]), mul(o[y], -1.0), mul(cross(n[y], o[y]), -1.0)];
                d = cand[k as usize];
            }
            dot(d, o[a]) < 0.7
        })
        .count()
}

fn densify(pos: &mut Vec<V3>, src: &mut Vec<u32>, tris: &mut Vec<[u32; 3]>, from: &mut Vec<u32>, lim: f32) {
    for _ in 0..16 {
        let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
        let mut any = false;
        let mut out: Vec<[u32; 3]> = Vec::with_capacity(tris.len());
        let mut out_from: Vec<u32> = Vec::with_capacity(tris.len());
        for (ti, t) in tris.iter().enumerate() {
            let m: [u32; 3] = core::array::from_fn(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if dist(pos[a as usize], pos[b as usize]) <= lim {
                    return u32::MAX;
                }
                *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    pos.push(mul(add(pos[a as usize], pos[b as usize]), 0.5));
                    src.push(src[a.min(b) as usize]);
                    (pos.len() - 1) as u32
                })
            });
            let cut = m.iter().filter(|x| **x != u32::MAX).count();
            any |= cut > 0;
            let mut put = |x: [u32; 3]| {
                out.push(x);
                out_from.push(from[ti]);
            };
            match cut {
                0 => put(*t),
                3 => {
                    put([t[0], m[0], m[2]]);
                    put([m[0], t[1], m[1]]);
                    put([m[2], m[1], t[2]]);
                    put([m[0], m[1], m[2]]);
                }
                1 => {
                    let r = (0..3).find(|k| m[*k] != u32::MAX).unwrap();
                    let (a, b, c) = (t[r], t[(r + 1) % 3], t[(r + 2) % 3]);
                    put([a, m[r], c]);
                    put([m[r], b, c]);
                }
                _ => {
                    let r = ((0..3).find(|k| m[*k] == u32::MAX).unwrap() + 1) % 3;
                    let (a, b, c) = (t[r], t[(r + 1) % 3], t[(r + 2) % 3]);
                    let (m0, m1) = (m[r], m[(r + 1) % 3]);
                    put([m0, b, m1]);
                    put([a, m0, m1]);
                    put([a, m1, c]);
                }
            }
        }
        *tris = out;
        *from = out_from;
        if !any {
            break;
        }
    }
}

fn split_pinches(pos: &mut Vec<V3>, src: &mut Vec<u32>, tris: &mut [[u32; 3]]) -> usize {
    let n = pos.len();
    let mut inc: Vec<Vec<u32>> = vec![Vec::new(); n];
    for (t, tri) in tris.iter().enumerate() {
        for v in tri {
            inc[*v as usize].push(t as u32);
        }
    }
    let mut made = 0;
    for v in 0..n {
        let l = &inc[v];
        if l.len() < 2 {
            continue;
        }
        let mut comp: Vec<usize> = (0..l.len()).collect();
        let root = |c: &mut Vec<usize>, mut i: usize| {
            while c[i] != i {
                i = c[i];
            }
            i
        };
        for i in 0..l.len() {
            for j in i + 1..l.len() {
                let (a, b) = (tris[l[i] as usize], tris[l[j] as usize]);
                if a.iter().any(|x| *x as usize != v && b.contains(x)) {
                    let (ri, rj) = (root(&mut comp, i), root(&mut comp, j));
                    if ri != rj {
                        comp[ri.max(rj)] = ri.min(rj);
                    }
                }
            }
        }
        let mut ids: Vec<(usize, u32)> = Vec::new();
        for i in 0..l.len() {
            let r = root(&mut comp, i);
            if r == root(&mut comp, 0) {
                continue;
            }
            let id = match ids.iter().find(|x| x.0 == r) {
                Some(x) => x.1,
                None => {
                    pos.push(pos[v]);
                    src.push(src[v]);
                    made += 1;
                    ids.push((r, (pos.len() - 1) as u32));
                    (pos.len() - 1) as u32
                }
            };
            for k in tris[l[i] as usize].iter_mut() {
                if *k as usize == v {
                    *k = id;
                }
            }
        }
    }
    made
}

pub fn retopo(m: &Mesh, rig: Option<&Rig>, o: &Opts) -> Result<(Mesh, Stats), String> {
    let mut st = Stats::default();
    let mut t0 = Instant::now();
    let mut lap = |st: &mut Stats, name: &'static str| {
        st.ms.push((name, t0.elapsed().as_secs_f64() * 1000.0));
        t0 = Instant::now();
    };
    let w = topo::weld(&m.pos, 0.0);
    let mut pos: Vec<V3> = w.rep.iter().map(|r| m.pos[*r as usize]).collect();
    let mut src: Vec<u32> = w.rep.clone();
    let (mut tris, mut from): (Vec<[u32; 3]>, Vec<u32>) = (0..m.nt())
        .map(|t| (m.tri(t).map(|v| w.class[v]), t as u32))
        .filter(|(t, _)| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
        .unzip();
    if let Some(axis) = o.sym {
        let (lo, hi) = m.bounds();
        let (p2, s2, t2, f2) = rt_sym::cut(&pos, &tris, axis, len(sub(hi, lo)) * 1e-6);
        src = s2.iter().map(|v| src[*v as usize]).collect();
        from = f2.iter().map(|t| from[*t as usize]).collect();
        (pos, tris) = (p2, t2);
    }
    if tris.is_empty() {
        return Err("The mesh has no faces".into());
    }
    st.pinches = split_pinches(&mut pos, &mut src, &mut tris);
    let area: f64 = tris.iter().map(|t| 0.5 * len(cross(sub(pos[t[1] as usize], pos[t[0] as usize]), sub(pos[t[2] as usize], pos[t[0] as usize]))) as f64).sum();
    let want = if o.sym.is_some() { o.faces.div_ceil(2) } else { o.faces };
    let rho = if o.edge > 0.0 { o.edge } else { (area / want.max(1) as f64).sqrt() as f32 };
    st.edge = rho;
    let s = if o.subdivide { 2.0 * rho } else { rho };
    densify(&mut pos, &mut src, &mut tris, &mut from, s * 0.5);
    lap(&mut st, "weld");
    let mats: Vec<u16> = from.iter().map(|t| m.tri_mat[*t as usize]).collect();
    let feat = rt_feat::creases(&pos, &tris, &mats, o.sharp, o.mats, s);
    st.crease_verts = feat.crease_verts;
    st.corners = feat.corners;
    st.corner_kinds = feat.kinds;
    if !o.dump.is_empty() {
        crate::rt_dump::feat(&o.dump, &pos, &feat, s * 0.04)?;
    }
    let mut levels = crate::rt_smooth::levels(&pos, &tris, o.smooth * s, o.sharp);
    st.samples = pos.len();
    st.levels = levels.len();
    st.sizes = levels.iter().map(|l| l.len()).collect();
    let mut cons0 = feat.cons.clone();
    if let (Some(rig), true) = (rig, o.bones > 0.0) {
        let skin = m.skinned().then(|| {
            let j: Vec<[u16; 4]> = src.iter().map(|v| m.joints[*v as usize]).collect();
            let wt: Vec<[f32; 4]> = src.iter().map(|v| m.weights[*v as usize]).collect();
            (j, wt)
        });
        rt_feat::bones(&pos, &levels[0].n, rig, skin.as_ref().map(|(j, w)| (j.as_slice(), w.as_slice())), o.bones, &mut cons0);
    }
    let mut cons: Vec<Vec<Cons>> = vec![cons0];
    for k in 1..levels.len() {
        let c = rt_field::coarsen_cons(&levels[k], &cons[k - 1]);
        cons.push(c);
    }
    lap(&mut st, "graph");
    let (ofield, qfield) = rt_field::solve(&levels, &cons, s, o.iters.clamp(1, 100), o.seed);
    lap(&mut st, "field");
    let l0 = levels.swap_remove(0);
    drop(levels);
    st.o_sing = orientation_singularities(&l0.n, &ofield, &tris);
    let fixed = o.consistent.then(|| {
        let mut off = crate::rt_consist::Offsets::new(&l0, &ofield, &qfield, s);
        let cs = off.fix(&tris, 4000, o.cones);
        st.p_sing = [cs.before, cs.after, cs.pairs];
        st.p_left = cs.left;
        off.class()
    });
    let g = rt_extract::graph(&l0, &ofield, &qfield, &cons[0], s, fixed.as_ref());
    let g = rt_clean::graph(&g, s);
    {
        let mut deg = vec![0usize; g.pos.len()];
        for e in &g.edges {
            deg[e[0] as usize] += 1;
            deg[e[1] as usize] += 1;
        }
        for (v, d) in deg.iter().enumerate() {
            if *d > 0 && !g.open.get(v).copied().unwrap_or(false) {
                st.g_valence[(*d).clamp(3, 6) - 3] += 1;
            }
        }
    }
    let rings = rt_extract::rings(&g);
    let mut polys = rt_extract::faces(&rings, 8);
    (st.dropped, st.filled) = rt_clean::fix_faces(&mut polys, &g, &g.open);
    if !o.subdivide {
        crate::rt_pure::split_big(&mut polys, &g.pos);
    }
    st.paired = rt_clean::pair_tris(&mut polys, &g.pos);
    if !o.subdivide {
        st.tris_left = crate::rt_pure::pair_far(&mut polys, &g.pos, 64);
    }
    for f in &polys {
        st.polys[(f.len().min(6)) - 3] += 1;
    }
    lap(&mut st, "extract");
    let soup: Vec<[V3; 3]> = tris.iter().map(|t| t.map(|v| pos[v as usize])).collect();
    let bvh = Bvh::build(&soup);
    let segs = Segs::new(&feat.segs, s);
    let surf = rt_finish::Surf { bvh: &bvh, segs: &segs, reach: s * 4.0, seg_reach: s };
    let gpos: Vec<V3> = (0..g.pos.len()).map(|i| surf.snap(g.pos[i], g.kind[i])).collect();
    let mut q = if o.subdivide { rt_finish::split(&gpos, &g.kind, &polys, &surf) } else { rt_finish::from_polys(&gpos, &g.kind, &polys) };
    if !o.subdivide {
        (st.turned, st.collapsed) = crate::rt_opt::optimize(&mut q.pos, &q.kind, &mut q.quads, 8);
    }
    st.unstacked = rt_finish::unstack(&mut q, &surf);
    rt_finish::relax(&mut q, &surf, o.relax.min(100));
    st.unstacked += rt_finish::unstack(&mut q, &surf);
    if let Some(axis) = o.sym {
        q = rt_sym::mirror(&q, axis);
    }
    lap(&mut st, "finish");
    let out = build(m, &q, o.sharp);
    lap(&mut st, "carry");
    Ok((out, st))
}

fn build(m: &Mesh, q: &rt_finish::QMesh, sharp: f32) -> Mesh {
    let mut out = Mesh { mats: m.mats.clone(), ..Mesh::default() };
    let bvh = Bvh::build(&(0..m.nt()).map(|t| m.tri_pos(t)).collect::<Vec<_>>());
    for p in &q.pos {
        out.push(*p, Y, [0.0; 2], [255; 4]);
    }
    let (lo, hi) = m.bounds();
    let reach = len(sub(hi, lo)) + 1.0;
    for f in &q.quads {
        let k = if f[3] == u32::MAX { 3 } else { 4 };
        let c = mul(f[..k].iter().fold([0f32; 3], |s, v| add(s, q.pos[*v as usize])), 1.0 / k as f32);
        let mat = bvh.nearest(c, reach).map(|(t, _, _)| m.tri_mat[t as usize]).unwrap_or(0);
        out.push_tri(f[0], f[1], f[2], mat);
        if k == 4 {
            out.push_tri(f[0], f[2], f[3], mat);
        }
    }
    out.compact();
    let near = carry::nearest_all(m, &out.pos);
    for (v, n) in near.iter().enumerate() {
        if let Some((t, bw, _)) = n {
            let tri = m.tri(*t);
            let mut c = [0f32; 4];
            for k in 0..3 {
                for ch in 0..4 {
                    c[ch] += m.col[tri[k]][ch] as f32 * bw[k];
                }
            }
            out.col[v] = c.map(|x| (x + 0.5).clamp(0.0, 255.0) as u8);
        }
    }
    if carry::worth(m) {
        carry::carry(m, &mut out, &carry::What::default());
    }
    if crate::rt_uv::has_uv(m) {
        out = crate::rt_uv::carry_uv(m, &out);
    }
    normals::auto(&mut out, if sharp > 0.0 { sharp } else { 60.0 });
    out
}
