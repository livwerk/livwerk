use super::melt::{self, Core, size};
use super::ring::Ring;
use super::seam::{self, Truth};
use super::spin::{Axis, Dots, mirrors};
use super::wedge::Wedge;
use super::stick::{absorb, soup};
use super::{Low, kinds, pits};
use crate::ray::Bvh;
use crate::stage::Stage;
use engine_api::Value;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

pub enum Shape {
    Ring(Ring),
    Wedge(Wedge),
    Plain(Core),
    Tiled,
    Raw,
}

pub struct Lump {
    pub name: String,
    pub hi: Mesh,
    pub skin: Mesh,
    pub at: Vec<Xf>,
    pub apart: usize,
    pub shape: Shape,
    pub note: String,
    pub tris: Option<usize>,
    pub gain: f32,
    pub rough: f32,
    pub fuss: f32,
    pub most: f32,
    pub loss: f32,
    pub rims: Vec<Vec<u32>>,
    pub both: bool,
    pub glimpse: Vec<(V3, V3)>,
    pub truth: Option<Truth>,
}

pub struct Want {
    pub off: f32,
    pub fill: f32,
    pub parts: Vec<(String, Value)>,
    pub apart: Vec<Vec<String>>,
    pub texel: f32,
    pub step: usize,
    pub wide: f32,
    pub eyes: Vec<V3>,
    pub bare: bool,
}

fn hits(name: &str, pat: &str) -> bool {
    format!(".{name}.").contains(&format!(".{pat}."))
}

fn family(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |x| x.0)
}

impl Lump {
    pub fn times(&self) -> usize {
        self.at.len() * if let Shape::Wedge(w) = &self.shape { w.copies.len() } else { 1 }
    }

    pub fn places(&self) -> Vec<Xf> {
        match &self.shape {
            Shape::Wedge(w) => self.at.iter().flat_map(|a| w.copies.iter().map(|c| a.mul(*c))).collect(),
            _ => self.at.clone(),
        }
    }

    pub fn full(&self) -> Mesh {
        let mut m = self.hi.clone();
        m.append(&self.skin, Xf::ID);
        m
    }

    pub fn bakes(&self) -> bool {
        !matches!(self.shape, Shape::Tiled | Shape::Raw)
    }

    pub fn build(&self, e: f32, longest: f32, quick: bool) -> Low {
        match &self.shape {
            Shape::Ring(r) => r.build(e, longest),
            Shape::Wedge(w) => w.build(e, self.truth.as_ref().filter(|_| !quick)),
            Shape::Plain(c) => {
                let mut out = Low::default();
                let tight = (!self.rims.is_empty()).then(|| super::wedge::fasten(c, &self.rims, e * 0.3));
                let c = tight.as_ref().unwrap_or(c);
                seam::sheet(&seam::finish(&c.mesh(&c.melt(e)), &[Xf::ID], self.truth.as_ref().filter(|_| !quick)), &mut out, quick);
                out
            }
            Shape::Tiled | Shape::Raw => {
                let mut m = crate::simplify_uv::simplify(&self.hi, &crate::simplify_uv::Opts { target: 4, max_error: e, uv_weight: 0.3, seam_weight: 0.3, only: None }, melt::CREASE).0;
                if let Some(t) = self.truth.as_ref().filter(|_| !quick) {
                    seam::relight(&mut m, t);
                }
                let mut out = Low { ray: m.nrm.clone(), flat: m.uv.clone(), chart: vec![0; m.nt()], tag: (0..m.nt() as u32).collect(), charts: 1, tags: m.nt() as u32, ..Low::default() };
                out.mesh = m;
                out
            }
        }
    }

    pub fn how(&self) -> String {
        match &self.shape {
            Shape::Ring(r) => format!("turned surface{}", if r.filled > 0.002 { format!(", {:.0}% of its section is grooves and holes, left to the texture", r.filled * 100.0) } else { String::new() }),
            Shape::Wedge(w) if w.copies.len() == 2 && w.copies[1].det() < 0.0 => "mirror symmetry, built from one half".into(),
            Shape::Wedge(w) => format!("{}-fold symmetry, built from one segment", w.copies.len()),
            Shape::Plain(_) => "reduced as usual".into(),
            Shape::Tiled => "tiled pattern kept, only reduced".into(),
            Shape::Raw => "transparent or glowing, material kept, only reduced".into(),
        }
    }
}

pub fn tail(n: &str) -> &str {
    n.rsplit('.').next().unwrap_or(n)
}

fn ringed(m: &Mesh, d: &Dots, w: &Want) -> Result<Ring, String> {
    let mut why = "no axis to turn about".to_string();
    for a in Axis::guess(m, d) {
        match Ring::of(m, a, w.off, w.fill, w.texel * 4.0) {
            Ok(r) => return Ok(r),
            Err(e) => why = e,
        }
    }
    Err(why)
}

fn welded(list: &mut Vec<Lump>, w: &Want) {
    let mut i = 0;
    while i < list.len() {
        let mut j = i + 1;
        while j < list.len() {
            let (a, b) = (&list[i], &list[j]);
            let near = |a: &Lump, b: &Lump| a.at.len() == 1 && b.at.len() == 1 && a.apart == b.apart && family(&a.name) == family(&b.name) && a.tris.is_none() && b.tris.is_none();
            let pair = match (&a.shape, &b.shape) {
                (Shape::Ring(p), Shape::Plain(_)) | (Shape::Plain(_), Shape::Ring(p)) if near(a, b) && coaxial(&a.hi, &b.hi, &p.axis, w.off) => Some((p.axis, p.count() + 1)),
                (Shape::Ring(p), Shape::Ring(q)) if near(a, b) && p.axis.same(&q.axis, w.off * 3.0) => Some((if p.big >= q.big { p.axis } else { q.axis }, p.count() + q.count())),
                _ => None,
            };
            let made = pair.and_then(|(x, n)| {
                let mut m = a.hi.clone();
                m.append(&b.hi, Xf::ID);
                Ring::of(&m, x, w.off, w.fill, w.texel * 4.0).ok().filter(|r| r.count() < n).map(|r| (m, r))
            });
            if let Some((m, r)) = made {
                let b = list.remove(j);
                let a = &mut list[i];
                (a.hi, a.shape) = (m, Shape::Ring(r));
                a.skin.append(&b.skin, Xf::ID);
                a.glimpse.extend(b.glimpse);
                a.name = format!("{}、{}", a.name, tail(&b.name));
                a.note = [a.note.as_str(), b.note.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(";");
                (a.gain, a.rough) = (a.gain.max(b.gain), a.rough.max(b.rough));
                j = i + 1;
            } else {
                j += 1;
            }
        }
        i += 1;
    }
}

fn coaxial(a: &Mesh, b: &Mesh, x: &Axis, off: f32) -> bool {
    [a, b].iter().all(|m| {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        m.pos.iter().map(|p| x.flat(*p)).for_each(|p| (0..2).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]))));
        (0..2).all(|k| (lo[k] + hi[k]).abs() < off * 4.0) && (hi[0] - lo[0] - hi[1] + lo[1]).abs() < off * 8.0
    })
}

pub fn gather(st: &Stage, ids: &[String], w: &Want) -> (Vec<Lump>, Vec<String>) {
    let mut own = Stage { objs: st.objs.clone(), mats: st.mats.clone(), texs: st.texs.clone(), ..Stage::default() };
    let mut groups: Vec<Vec<String>> = vec![Vec::new(); w.apart.len() + 1];
    ids.iter().for_each(|id| groups[w.apart.iter().position(|l| l.iter().any(|p| hits(id, p))).map_or(0, |k| k + 1)].push(id.clone()));
    for l in &mut groups {
        if w.bare { crate::budget_draw::twins(&mut own, l); } else { super::same::same(&mut own, l); }
    }
    let left: Vec<(usize, String)> = groups.into_iter().enumerate().flat_map(|(k, l)| l.into_iter().map(move |id| (k, id))).collect();
    let mut list: Vec<Lump> = left.iter().filter_map(|(apart, id)| {
        let apart = *apart;
        let o = own.objs.get(id)?;
        let places = o.places();
        let (first, back) = (*places.first()?, places.first()?.inverse()?);
        let mut hi = o.mesh.clone();
        hi.transform(first);
        if hi.nt() == 0 {
            return None;
        }
        let part = |k: &str| w.parts.iter().filter(|p| hits(id, &p.0)).find_map(|p| (!p.1[k].is_null()).then(|| p.1[k].clone()));
        let keep = part("keep").and_then(|v| v.as_bool());
        let shape = if kinds::glows(st, &hi) { Shape::Raw } else if w.bare || keep.unwrap_or_else(|| kinds::fine(st, &hi, w.texel / (1 << w.step) as f32) && !super::hull::busy(&hi, w.off)) { Shape::Tiled } else { Shape::Plain(Core::default()) };
        Some(Lump { name: id.clone(), at: places.iter().map(|x| x.mul(back)).collect(), hi, skin: Mesh::new(), apart, shape, note: String::new(), tris: part("tris").and_then(|v| v.as_f64()).map(|x| x as usize), gain: part("gain").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32, rough: 0.0, fuss: 0.0, most: f32::MAX, loss: 0.0, rims: Vec::new(), both: kinds::both(st, &o.mesh), glimpse: Vec::new(), truth: None })
    }).collect();
    let open: Vec<f64> = crate::par::rows(list.len() as u32, &|i| { let m = &list[i as usize].hi; super::grid::shut(m).iter().enumerate().filter(|x| !x.1).map(|x| len(m.face_normal(x.0)) as f64 * 0.5).sum::<f64>() / m.area().max(1e-20) });
    for (l, open) in list.iter_mut().zip(open) {
        l.both &= open > 0.5;
        if open < 0.01 && l.hi.volume() < 0.0 {
            l.hi.flip();
        }
    }
    list.iter_mut().for_each(|l| l.fuss = ((0.4 - size(&l.hi) / w.wide) / 0.22).clamp(0.0, 1.0));
    super::eyes::look(st, ids, &mut list, &w.eyes);
    let gone = absorb(&mut list, w.off);
    let shaped = crate::par::rows(list.len() as u32, &|i| {
        let l = &list[i as usize];
        if !l.bakes() {
            return None;
        }
        let d = Dots::of(&l.hi);
        Some(ringed(&l.hi, &d, w))
    });
    for (l, s) in list.iter_mut().zip(shaped) {
        match s {
            Some(Ok(r)) if r.build(w.off * 0.4, w.wide).mesh.nt() * 10 < l.hi.nt() * 9 => l.shape = Shape::Ring(r),
            Some(Ok(_)) => {}
            Some(Err(_)) | None => {}
        }
    }
    welded(&mut list, w);
    for l in &mut list {
        let full = l.full();
        if let Shape::Ring(r) = &mut l.shape {
            r.feel(st, &full, w.off * 0.12);
        }
    }
    let (mut all, mut owner) = (Vec::new(), Vec::new());
    for (i, l) in list.iter().enumerate() {
        for x in l.at.iter() {
            all.extend(soup(&l.hi).into_iter().map(|t| t.map(|p| x.point(p))));
            owner.resize(all.len(), i as u32);
        }
    }
    let world = Bvh::build(&all);
    list.iter_mut().filter(|l| matches!(l.shape, Shape::Tiled)).for_each(|l| if let Some(m) = super::sparse::sparse(&l.hi, w.step) {
        l.loss = super::sparse::loss(&l.hi, w.step);
        l.hi = m;
        l.note = "too many fragments, kept some and enlarged them".into();
    });
    let made = crate::par::rows(list.len() as u32, &|i| {
        let l = &list[i as usize];
        let busy = |c: V3, n: V3, wide: f32| {
            let u = perp(n);
            let v = cross(n, u);
            [(0.0, 0.0), (0.25, 0.0), (-0.25, 0.0), (0.0, 0.25), (0.0, -0.25)].iter().filter(|(a, b)| world.blocked(add(madd(c, n, wide * 0.3), add(mul(u, a * wide), mul(v, b * wide))), mul(n, -1.0), 0.0, wide * 1.3, &mut |t, _, _, _| owner[t as usize] != i)).count() > 2
        };
        if !matches!(l.shape, Shape::Plain(_)) {
            return None;
        }
        let (m, n) = if w.fill > 0.0 { pits::fill(&l.hi, w.fill, &busy) } else { (l.hi.clone(), 0) };
        let coat = super::hull::hull(&m, w.off);
        let clad = coat.is_some();
        let m = coat.unwrap_or(m);
        let few = super::sparse::sparse(&m, w.step);
        let loss = if few.is_some() { super::sparse::loss(&m, w.step) } else { 0.0 };
        let m = few.unwrap_or(m);
        let most = super::hull::most(&m);
        let d = Dots::of(&m);
        let mut some = d.some(1000);
        some.extend(d.each(1000));
        let mut tris = soup(&m);
        let skin = Dots::of(&l.skin);
        let loose = l.skin.nt() > 0 && w.step > 0 && size(&l.skin) < w.off * 8.0;
        if !loose {
            some.extend(skin.each(400));
            tris.extend(soup(&l.skin));
        }
        let tree = Bvh::build(&tris);
        let tol = w.off * 0.4;
        let told = |s: String| [if n > 0 { format!("filled {n} small holes") } else { String::new() }, if clad { "thin strips too dense, wrapped before reducing".into() } else { String::new() }, if loss > 0.0 { "too many fragments, kept some and enlarged them".into() } else { String::new() }, s].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(";");
        let odd = |x: f32| if x > 0.003 { format!("{:.1}% of the faces break the symmetry, built as symmetric", x * 100.0) } else { String::new() };
        let even = |x: &Xf| !loose || super::spin::agree(&Bvh::build(&soup(&l.skin)), &skin.each(400), x, tol) > 0.0;
        if m.nt() >= 24 {
            for a in Axis::guess(&m, &d) {
                if let Some((n, off)) = a.folds(&tree, &some, tol) {
                    let x = Wedge::fold(&m, &a, n);
                    if x.build(w.off * 0.06, None).mesh.nt() * n * 10 > m.nt() * 9 {
                        break;
                    }
                    return Some((Shape::Wedge(x), told(odd(off)), even(&a.turn(std::f32::consts::TAU / n as f32)), (Truth::of(&m, w.off, w.texel), most, loss)));
                }
            }
            if let Some((at, n, off)) = mirrors(&d, &tree, &some, tol) {
                let x = Wedge::halves(&m, at, n);
                if x.build(w.off * 0.06, None).mesh.nt() * 20 > m.nt() * 9 {
                    return Some((Shape::Plain(melt::core(&m)), told(String::new()), true, (Truth::of(&m, w.off, w.texel), most, loss)));
                }
                return Some((Shape::Wedge(x), told(odd(off)), even(&super::spin::flip(at, n)), (Truth::of(&m, w.off, w.texel), most, loss)));
            }
        }
        let e = ringed(&l.hi, &d, w).err().unwrap_or_default();
        Some((Shape::Plain(melt::core(&m)), told(format!("no symmetry found: {e}")), true, (Truth::of(&m, w.off, w.texel), most, loss)))
    });
    for (l, s) in list.iter_mut().zip(made) {
        if let Some((s, n, even, (truth, most, loss))) = s {
            (l.shape, l.truth, l.most, l.loss) = (s, Some(truth), most, loss);
            if !even {
                l.skin = Mesh::new();
            }
            l.note = [l.note.as_str(), n.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(";");
        }
    }
    let rims: Vec<Vec<Vec<u32>>> = crate::par::rows(list.len() as u32, &|i| {
        let l = &list[i as usize];
        let Shape::Plain(c) = &l.shape else { return Vec::new() };
        if l.at.len() > 1 || l.loss > 0.0 {
            return Vec::new();
        }
        let all = super::wedge::rims(c);
        if all.len() > 24 {
            return Vec::new();
        }
        let spot: std::collections::HashMap<u32, V3> = c.same.iter().zip(&c.pos).map(|(s, p)| (*s, *p)).collect();
        let near = |p: V3| [X, Y, Z].into_iter().any(|d| [1.0, -1.0].into_iter().any(|s| world.blocked(madd(p, d, -s * w.off * 4.0), mul(d, s), 0.0, w.off * 8.0, &mut |t, _, _, _| owner[t as usize] != i)));
        all.into_iter().filter(|l| l.iter().filter(|v| near(spot[*v])).count() * 5 > l.len()).collect()
    });
    list.iter_mut().zip(rims).for_each(|(l, r)| l.rims = r);
    list.iter_mut().for_each(|l| l.most = l.most.min(size(&l.hi) * 0.06));
    list.iter_mut().filter(|l| !l.bakes()).for_each(|l| l.truth = Some(Truth::of(&l.hi, w.off, w.texel)));
    (list, gone)
}
