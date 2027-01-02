use crate::carry::bary;
use crate::ray::Bvh;
use crate::stage::{Obj, Stage};
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub tri: u32,
    pub w: [f32; 3],
    pub off: V3,
}

#[derive(Clone, Debug)]
pub struct Ride {
    tris: Vec<[u32; 3]>,
    weld: Vec<u32>,
    many: usize,
    pub list: Vec<Anchor>,
}

impl Ride {
    pub fn on(m: &Mesh, list: Vec<Anchor>) -> Ride {
        let w = topo::weld(&m.pos, 0.0);
        Ride { tris: (0..m.nt()).map(|t| m.tri(t).map(|v| v as u32)).collect(), many: w.n, weld: w.class.iter().map(|c| *c as u32).collect(), list }
    }

    pub fn bind(m: &Mesh, pts: &[V3]) -> Ride {
        let soup: Vec<[V3; 3]> = (0..m.nt()).map(|t| m.tri_pos(t)).collect();
        let (bvh, (lo, hi)) = (Bvh::build(&soup), m.bounds());
        let reach = len(sub(hi, lo)) * 4.0 + 1.0;
        let list = pts.iter().map(|p| bvh.nearest(*p, reach).map_or(Anchor { tri: 0, w: [1.0, 0.0, 0.0], off: [0.0; 3] }, |(t, q, _)| Anchor { tri: t, w: bary(&soup[t as usize], q), off: [0.0; 3] })).collect();
        let mut me = Ride::on(m, list);
        let seats = me.at(&m.pos, &me.normals(&m.pos));
        for ((a, s), p) in me.list.iter_mut().zip(seats).zip(pts) {
            let d = sub(*p, s.t);
            a.off = [dot(d, s.x), dot(d, s.y), dot(d, s.z)];
        }
        me
    }

    pub fn normals(&self, pos: &[V3]) -> Vec<V3> {
        let mut sum = vec![[0f32; 3]; self.many];
        for t in &self.tris {
            let [a, b, c] = t.map(|v| pos[v as usize]);
            let n = cross(sub(b, a), sub(c, a));
            for v in t {
                let k = self.weld[*v as usize] as usize;
                sum[k] = add(sum[k], n);
            }
        }
        self.weld.iter().map(|c| norm_or(sum[*c as usize], Y)).collect()
    }

    pub fn seat(&self, a: &Anchor, pos: &[V3], nrm: &[V3]) -> Xf {
        let t = self.tris[a.tri as usize].map(|v| v as usize);
        let mix = |l: &[V3]| add(add(mul(l[t[0]], a.w[0]), mul(l[t[1]], a.w[1])), mul(l[t[2]], a.w[2]));
        let (p, n, e) = (mix(pos), norm_or(mix(nrm), Y), sub(pos[t[1]], pos[t[0]]));
        let x = norm_or(madd(e, n, -dot(e, n)), perp(n));
        let y = cross(n, x);
        Xf { x, y, z: n, t: madd(madd(madd(p, x, a.off[0]), y, a.off[1]), n, a.off[2]) }
    }

    pub fn at(&self, pos: &[V3], nrm: &[V3]) -> Vec<Xf> {
        const RUN: usize = 4096;
        crate::par::rows_if(self.list.len() > RUN, self.list.len().div_ceil(RUN) as u32, &|k| {
            let from = k as usize * RUN;
            self.list[from..(from + RUN).min(self.list.len())].iter().map(|a| self.seat(a, pos, nrm)).collect::<Vec<Xf>>()
        }).into_iter().flatten().collect()
    }
}

pub struct Patch {
    pub obj: Obj,
    pub from: Vec<u32>,
    pub ride: Ride,
}

impl Patch {
    pub fn seat(&self, pos: &[V3]) -> Xf {
        self.ride.at(pos, &self.ride.normals(pos))[0]
    }
}

type Kept = (String, u128, V3, Arc<Patch>);

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

pub fn patch(st: &Stage, id: &str, at: V3) -> Result<Arc<Patch>, ApiError> {
    let o = st.obj(id)?;
    let mark = st.objs.digest_of(id).unwrap_or(0);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = kept.iter().find(|k| k.0 == id && k.1 == mark && k.2 == at) {
        return Ok(k.3.clone());
    }
    let mut whole = o.mesh.clone();
    whole.pos.iter_mut().for_each(|p| *p = o.xf.point(*p));
    let full = Ride::bind(&whole, &[at]);
    let a = full.list[0];
    let core = full.tris[a.tri as usize].map(|v| full.weld[v as usize]);
    let ring: Vec<usize> = (0..full.tris.len()).filter(|t| full.tris[*t].iter().any(|v| core.contains(&full.weld[*v as usize]))).collect();
    let mut from: Vec<u32> = ring.iter().flat_map(|t| full.tris[*t]).collect();
    from.sort_unstable();
    from.dedup();
    let pick = |v: u32| from.binary_search(&v).unwrap_or(0) as u32;
    let m = &o.mesh;
    let of = |k: &u32| *k as usize;
    let mut small = Mesh { pos: from.iter().map(|k| m.pos[of(k)]).collect(), nrm: from.iter().map(|k| m.nrm[of(k)]).collect(), mats: m.mats.clone(), ..Mesh::default() };
    small.uv = vec![[0.0; 2]; from.len()];
    small.col = vec![[255; 4]; from.len()];
    small.idx = ring.iter().flat_map(|t| full.tris[*t].map(pick)).collect();
    small.tri_mat = vec![0; ring.len()];
    if m.skinned() {
        small.joints = from.iter().map(|k| m.joints[of(k)]).collect();
        small.weights = from.iter().map(|k| m.weights[of(k)]).collect();
    }
    small.morphs = m.morphs.iter().map(|s| engine_core_mesh::chan::Morph { name: s.name.clone(), weight: s.weight, dpos: from.iter().filter_map(|k| s.dpos.get(of(k)).copied()).collect(), dnrm: from.iter().filter_map(|k| s.dnrm.get(of(k)).copied()).collect() }).collect();
    let tri = ring.iter().position(|t| *t == a.tri as usize).unwrap_or(0) as u32;
    let mut ride = Ride::on(&small, vec![Anchor { tri, ..a }]);
    ride.weld = from.iter().map(|k| full.weld[of(k)]).collect();
    let mut names = ride.weld.clone();
    names.sort_unstable();
    names.dedup();
    ride.weld.iter_mut().for_each(|c| *c = names.binary_search(c).unwrap_or(0) as u32);
    ride.many = names.len();
    let obj = Obj { mesh: small, inst: Vec::new(), ..o.clone() };
    let out = Arc::new(Patch { obj, from, ride });
    if kept.len() >= 64 {
        kept.remove(0);
    }
    kept.push((id.to_string(), mark, at, out.clone()));
    Ok(out)
}
