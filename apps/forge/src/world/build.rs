use super::ground::Ground;
use super::kind::{FAR, Kind, LEAF, painted};
use super::spec::{Put, Spec};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::sync::Arc;

pub type Kinds = BTreeMap<String, Arc<Kind>>;

pub struct Group {
    pub kind: String,
    pub lods: Vec<usize>,
    pub at: Vec<Xf>,
}

pub struct Built {
    pub meshes: Vec<(String, Mesh)>,
    pub groups: Vec<Group>,
    pub err: f32,
    pub lo: V3,
    pub hi: V3,
}

pub const MELT: u32 = 3;
const MANY: usize = 150_000;
const FEW: usize = 60_000;
const LIFT: f32 = 0.03;

pub struct Skin<'a> {
    pub name: &'a (dyn Fn(&str) -> String + Sync),
    pub tile: &'a (dyn Fn(&str) -> f32 + Sync),
    pub tint: &'a (dyn Fn(&str) -> V3 + Sync),
}

fn stand(g: &Ground, p: &Put, size: f32) -> Xf {
    let (y, n) = g.at(p.x, p.z);
    let y = p.y.unwrap_or(y);
    let up = if p.y.is_some() { Y } else { norm(lerp(Y, n, p.follow)) };
    let z = norm_or(sub(Z, mul(up, dot(Z, up))), perp(up));
    let base = Xf { x: cross(up, z), y: up, z, t: madd([p.x, y, p.z], up, -p.sink * p.scale) };
    base.mul(Xf::rotate(rotate(X, Y, p.way), p.lean)).mul(Xf::rotate(Y, p.spin)).mul(Xf::scale([p.scale * size, p.scale, p.scale * size]))
}

fn keep(p: &Put, share: f32) -> bool {
    share >= 1.0 || engine_core_trace::scene::hash01(p.x.to_bits() ^ p.z.to_bits().rotate_left(13)) < share
}

pub fn build(s: &Spec, kinds: &Kinds, skin: &Skin) -> Built {
    let g = Ground::new(s);
    let (l, fine) = (s.at[0], s.fine());
    let mut out = Built { meshes: Vec::new(), groups: Vec::new(), err: if l == 0 { 0.0 } else { fine.max(g.rough().min(fine * 4.0)) }, lo: [f32::MAX; 3], hi: [f32::MIN; 3] };
    let melt = l >= MELT;
    let ground = if melt { g.mesh(FAR, 1.0, (skin.tint)(&s.mat)) } else { g.mesh(&(skin.name)(&s.mat), (skin.tile)(&s.mat), [1.0; 3]) };
    out.meshes.push(("ground".into(), ground));
    let mut far = Mesh::new();
    let lift = LIFT * (1u32 << l) as f32;
    for (k, w) in s.ways.iter().enumerate() {
        let mut m = Mesh::new();
        g.drape(w, lift * (1.0 + k as f32 * 0.1), &mut m);
        if m.nt() == 0 {
            continue;
        }
        if melt {
            let c = (skin.tint)(&w.mat).map(|x| (x * 255.0 + 0.5).min(255.0) as u8);
            m.col.fill([c[0], c[1], c[2], 255]);
            m.mats = vec![FAR.into()];
            far.append(&m, Xf::ID);
        } else {
            let t = (skin.tile)(&w.mat);
            m.uv.iter_mut().for_each(|u| *u = [u[0] / t, u[1] / t]);
            m.mats = vec![(skin.name)(&w.mat)];
            out.meshes.push((format!("way {k}"), m));
        }
    }
    let list: Vec<(&String, &Arc<Kind>, Vec<&Put>)> = s.puts.iter().filter_map(|(n, l)| {
        let k = kinds.get(n)?;
        let wide = k.wide;
        Some((n, k, l.iter().filter(|p| wide * p.scale > fine * 1.2 || s.at[0] == 0).collect::<Vec<_>>()))
    }).filter(|x| !x.2.is_empty()).collect();
    let cost = |err: f32| -> usize { list.iter().map(|(_, k, l)| k.lods[k.pick(err)].mesh.nt() * l.len()).sum() };
    let most = if melt { FEW } else { MANY };
    let mut err = fine;
    for _ in 0..4 {
        if l == 0 || cost(err) <= most {
            break;
        }
        err *= 1.5;
    }
    let share = if l == 0 { 1.0 } else { most as f32 / cost(err).max(1) as f32 };
    let size = if share < 1.0 { (1.0 / share).sqrt().min(2.5) } else { 1.0 };
    for (n, k, puts) in list {
        let at: Vec<Xf> = puts.iter().filter(|p| puts.len() < 8 || keep(p, share)).map(|p| stand(&g, p, if puts.len() < 8 { 1.0 } else { size })).collect();
        if at.is_empty() {
            continue;
        }
        if melt {
            let i = k.pick(err);
            let m = &k.lods[i].mesh;
            let flat;
            let m = if m.mats.iter().all(|m| m == FAR || m == LEAF) { m } else { flat = painted(m, k, false); &flat };
            at.iter().for_each(|x| far.append(m, *x));
            continue;
        }
        let lods = if l == 0 { (0..k.lods.len()).collect() } else { vec![k.pick(err)] };
        let (lo, hi) = k.lods[0].mesh.bounds();
        for x in &at {
            for c in 0..8 {
                let p = x.point([0, 1, 2].map(|a| if c >> a & 1 == 0 { lo[a] } else { hi[a] }));
                (out.lo, out.hi) = (vmin(out.lo, p), vmax(out.hi, p));
            }
        }
        out.groups.push(Group { kind: n.clone(), lods, at });
    }
    if far.nt() > 0 {
        out.meshes.push(("far".into(), far));
    }
    for (_, m) in &out.meshes {
        let (lo, hi) = m.bounds();
        (out.lo, out.hi) = (vmin(out.lo, lo), vmax(out.hi, hi));
    }
    out
}

pub fn water(s: &Spec, mat: &str, wide: f32) -> Option<Mesh> {
    let mut m = engine_core_mesh::prims::plane(mat, wide, wide, 1, 1);
    m.transform(Xf::translate([0.0, s.sea?, 0.0]));
    Some(m)
}
