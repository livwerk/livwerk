use crate::digest::{Hash, In, Out, Pack, Sink};
use crate::ray::Bvh;
use crate::stage::{Alpha, Mat, Stage, Tex};
use engine_api::{ApiError, Value};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const FAR: &str = "world.far";
pub const LEAF: &str = "world.leaf";
const PLAIN: usize = 1200;
const SPOTS: usize = 1500;
const FLAT: f32 = 0.07;
const LEAST: [usize; 2] = [40, 10];

#[derive(Clone)]
pub struct Lod {
    pub mesh: Mesh,
    pub err: f32,
}

#[derive(Clone)]
pub struct Move {
    pub name: String,
    pub mesh: Mesh,
}

#[derive(Clone, Default)]
pub struct Kind {
    pub moves: Vec<Move>,
    pub interact: Value,
    pub mats: BTreeMap<String, Mat>,
    pub texs: BTreeMap<String, Arc<Tex>>,
    pub lods: Vec<Lod>,
    pub wide: f32,
    pub high: f32,
    pub sway: bool,
    pub mark: u128,
}

pub fn far(two_sided: bool) -> Mat {
    let mut m = Mat { base: [1.0; 4], two_sided, ..Mat::default() };
    let _ = (m.set("surf.rough", &[0.95]), m.set("spec.strength", &[0.4]));
    m
}

fn slots(m: &mut Mat) -> [&mut Option<String>; 5] {
    [&mut m.base_tex, &mut m.normal_tex, &mut m.data_tex, &mut m.emit_tex, &mut m.ao_tex]
}

pub struct Names<'a> {
    st: &'a Stage,
    most: u32,
    had: BTreeMap<String, String>,
    pub mats: BTreeMap<String, Mat>,
    pub texs: BTreeMap<String, Arc<Tex>>,
}

impl<'a> Names<'a> {
    pub fn new(st: &'a Stage, most: u32) -> Names<'a> {
        Names { st, most, had: BTreeMap::new(), mats: BTreeMap::new(), texs: BTreeMap::new() }
    }

    fn tex(&mut self, name: &str) -> Option<String> {
        let t = self.st.texs.get(name)?;
        let t = if t.w.max(t.h) > self.most { Arc::new(crate::imgfile::shrink(t.as_ref().clone(), self.most)) } else { t.clone() };
        let id = format!("w{:012x}", crate::shelf::Digest::digest(&t) as u64 >> 16);
        self.texs.insert(id.clone(), t);
        Some(id)
    }

    pub fn of(&mut self, name: &str) -> String {
        if let Some(x) = self.had.get(name) {
            return x.clone();
        }
        let mut m = self.st.mat(name);
        for s in slots(&mut m) {
            *s = s.take().and_then(|t| self.tex(&t));
        }
        m.recipe = None;
        let id = format!("w{:012x}", crate::shelf::Digest::digest(&m) as u64 >> 16);
        self.mats.insert(id.clone(), m);
        self.had.insert(name.into(), id.clone());
        id
    }
}

fn mean(t: &Arc<Tex>) -> Arc<Tex> {
    let mut k = 0;
    while (t.w.min(t.h) >> k) > 32 {
        k += 1;
    }
    crate::mip::small(t, k)
}

pub fn average(m: &Mat, texs: &BTreeMap<String, Arc<Tex>>) -> V3 {
    let base = [m.base[0], m.base[1], m.base[2]];
    let Some(t) = m.base_tex.as_ref().and_then(|t| texs.get(t)).map(mean) else { return base };
    let n = (t.w * t.h) as f32;
    let mut sum = [0.0; 3];
    for y in 0..t.h {
        for x in 0..t.w {
            let c = engine_core_trace::tex::sample(t.as_ref(), [(x as f32 + 0.5) / t.w as f32, (y as f32 + 0.5) / t.h as f32]);
            sum = add(sum, [c[0], c[1], c[2]]);
        }
    }
    core::array::from_fn(|k| base[k] * sum[k] / n)
}

fn coverage(t: &Tex, cut: f32) -> f32 {
    let many = t.px.chunks_exact(4).filter(|p| p[3] as f32 / 255.0 >= cut).count();
    (many as f32 / (t.w * t.h).max(1) as f32).clamp(0.05, 1.0)
}

pub fn painted(m: &Mesh, k: &Kind, leafy: bool) -> Mesh {
    let mats: Vec<(Mat, Option<Arc<Tex>>, f32)> = m.mats.iter().map(|n| {
        let x = k.mats.get(n).cloned().unwrap_or_default();
        let t = x.base_tex.as_ref().and_then(|t| k.texs.get(t));
        let cover = match (x.alpha, t) { (Alpha::Mask(c), Some(t)) => coverage(t, c), (Alpha::Blend, _) => 0.7, _ => 1.0 };
        (x.clone(), t.map(mean), cover)
    }).collect();
    let mut sum = vec![([0f32; 3], 0f32); m.nv()];
    for t in 0..m.nt() {
        let v = m.tri(t);
        let (mat, tex, _) = &mats[m.tri_mat[t] as usize];
        let uv = v.map(|i| m.uv[i]);
        let mid = [(uv[0][0] + uv[1][0] + uv[2][0]) / 3.0, (uv[0][1] + uv[1][1] + uv[2][1]) / 3.0];
        let area = len(m.face_normal(t)).max(1e-12);
        for (c, i) in v.into_iter().enumerate() {
            let at = [(uv[c][0] + mid[0]) * 0.5, (uv[c][1] + mid[1]) * 0.5];
            let s = tex.as_ref().map_or([1.0; 4], |t| engine_core_trace::tex::sample(t.as_ref(), at));
            let glow = mat.rgb("surf.emit_rgb");
            let col = core::array::from_fn(|k| (mat.base[k] * s[k] * m.col[i][k] as f32 / 255.0 + glow[k] * 0.5).min(1.0));
            sum[i] = (madd(sum[i].0, col, area), sum[i].1 + area);
        }
    }
    let mut out = Mesh::new();
    (out.pos, out.nrm, out.idx) = (m.pos.clone(), m.nrm.clone(), m.idx.clone());
    out.uv = vec![[0.0; 2]; m.nv()];
    out.col = sum.iter().map(|(c, a)| { let q = mul(*c, 255.0 / a.max(1e-12)).map(|x| (x + 0.5) as u8); [q[0], q[1], q[2], 255] }).collect();
    out.mats = vec![if leafy { LEAF } else { FAR }.into()];
    out.tri_mat = vec![0; m.nt()];
    if mats.iter().any(|m| m.2 < 0.95) {
        let p = crate::thin::parts(m);
        let mut mid = vec![([0f32; 3], 0f32, 1f32); p.size.len()];
        for t in 0..m.nt() {
            let e = &mut mid[p.own[t] as usize];
            *e = (add(e.0, m.tri_pos(t).into_iter().fold([0.0; 3], add)), e.1 + 3.0, e.2.min(mats[m.tri_mat[t] as usize].2));
        }
        let mut done = vec![false; m.nv()];
        for t in 0..m.nt() {
            let (c, n, cover) = mid[p.own[t] as usize];
            if cover >= 0.95 {
                continue;
            }
            for i in m.tri(t) {
                if !core::mem::replace(&mut done[i], true) {
                    let c = mul(c, 1.0 / n);
                    out.pos[i] = add(c, mul(sub(out.pos[i], c), cover.sqrt()));
                }
            }
        }
    }
    out
}

fn parts(gear: &Value, ids: &[String]) -> (Vec<Move>, BTreeMap<String, usize>) {
    let all = &gear["interact"];
    if all.is_null() {
        return Default::default();
    }
    let list = |v: &Value| -> Vec<Value> { v.as_array().cloned().unwrap_or_default() };
    let mut sets: Vec<Value> = list(&gear["joints"]).iter().map(|j| j["ids"].clone()).collect();
    sets.extend(list(&all["controls"]).iter().map(|c| c["ids"].clone()));
    sets.extend(list(&all["states"]).iter().flat_map(|s| s["poses"].as_object().into_iter().flatten().flat_map(|(_, l)| list(l)).map(|p| p["ids"].clone()).collect::<Vec<_>>()));
    let (mut moves, mut seen, mut rides) = (Vec::new(), BTreeMap::new(), BTreeMap::new());
    for id in ids {
        let own: Vec<usize> = sets.iter().enumerate().filter(|(_, s)| s.as_array().is_some_and(|l| l.iter().any(|x| x == id.as_str()))).map(|x| x.0).collect();
        if own.is_empty() {
            continue;
        }
        let i = *seen.entry(own).or_insert_with(|| {
            moves.push(Move { name: id.clone(), mesh: Mesh::new() });
            moves.len() - 1
        });
        rides.insert(id.clone(), i);
    }
    (moves, rides)
}

fn spread(m: &Mesh) -> impl Iterator<Item = V3> + '_ {
    let mut sum = 0f64;
    let to: Vec<f64> = (0..m.nt()).map(|t| { sum += len(m.face_normal(t)) as f64 + 1e-12; sum }).collect();
    (0..SPOTS).map(move |k| {
        let at = (k as f64 + 0.5) / SPOTS as f64 * sum;
        let p = m.tri_pos(to.partition_point(|x| *x < at).min(m.nt() - 1));
        let (u, v) = ((k as f32 * 0.754_877_7).fract(), (k as f32 * 0.569_840_3).fract());
        let (u, v) = if u + v > 1.0 { (1.0 - u, 1.0 - v) } else { (u, v) };
        add(p[0], add(mul(sub(p[1], p[0]), u), mul(sub(p[2], p[0]), v)))
    })
}

fn off(full: &Mesh, m: &Mesh, share: f32) -> f32 {
    let tris: Vec<[V3; 3]> = (0..m.nt()).map(|t| m.tri_pos(t)).collect();
    let tree = Bvh::build(&tris);
    let (lo, hi) = full.bounds();
    let far = dist(lo, hi).max(1e-3);
    let mut l: Vec<f32> = spread(full).map(|p| tree.nearest(p, far).map_or(far, |x| x.2.sqrt())).collect();
    let k = ((l.len() as f32 * share) as usize).min(l.len() - 1);
    *l.select_nth_unstable_by(k, f32::total_cmp).1
}

fn block(m: &mut Mesh, lo: V3, hi: V3, tint: V3) {
    for side in 0..6 {
        let (a, up) = (side / 2, side % 2 == 1);
        let (b, c) = ((a + 1) % 3, (a + 2) % 3);
        let first = m.pos.len() as u32;
        for [s, t] in [[false, false], [true, false], [true, true], [false, true]] {
            let (mut p, mut n) = (lo, [0.0; 3]);
            (p[a], n[a]) = if up { (hi[a], 1.0) } else { (lo[a], -1.0) };
            (p[b], p[c]) = (if s { hi[b] } else { lo[b] }, if t { hi[c] } else { lo[c] });
            m.pos.push(p);
            m.nrm.push(n);
            m.uv.push([0.0; 2]);
            m.col.push([tint[0], tint[1], tint[2], 1.0].map(|x| (x * 255.0 + 0.5) as u8));
        }
        m.idx.extend(if up { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] }.map(|k| first + k));
        m.tri_mat.extend([0; 2]);
    }
    if m.mats.is_empty() {
        m.mats.push(FAR.into());
    }
}

impl Kind {
    pub fn take(st: &mut Stage, texture: u32, quick: bool) -> Result<Kind, ApiError> {
        let ids: Vec<String> = st.objs.keys().cloned().collect();
        if !quick {
            crate::glb_bake::settle(st, &ids)?;
        }
        let mut names = Names::new(st, texture);
        let (mut moves, rides) = parts(&st.gear, &ids);
        let (mut body, mut sway) = (Mesh::new(), false);
        let mut crude = Mesh::new();
        for id in &ids {
            let o = st.obj(id)?;
            let mut mesh = o.mesh.clone();
            sway |= mesh.attrs.iter().any(|a| a.name == "_SWAY");
            mesh.mats.iter_mut().for_each(|n| *n = names.of(n));
            (mesh.joints, mesh.weights, mesh.uv2, mesh.morphs, mesh.attrs) = Default::default();
            if quick {
                let tint = mesh.mats.first().and_then(|n| names.mats.get(n)).map_or([0.5; 3], |m| average(m, &names.texs));
                let (lo, hi) = o.bounds();
                let [a, b, c] = sub(hi, lo);
                if mesh.area() * o.copies() as f64 > 0.6 * (a * b + b * c + c * a) as f64 {
                    block(&mut crude, lo, hi, tint);
                }
            }
            let to = match rides.get(id) { Some(i) => &mut moves[*i].mesh, None => &mut body };
            o.places().into_iter().for_each(|x| to.append(&mesh, x));
        }
        moves.iter_mut().for_each(|m| m.mesh.compact());
        body.compact();
        super::plain::fewer(&mut names.mats, &mut names.texs, &mut std::iter::once(&mut body).chain(moves.iter_mut().map(|m| &mut m.mesh)).collect::<Vec<_>>());
        let mut whole = body.clone();
        moves.iter().for_each(|m| whole.append(&m.mesh, Xf::ID));
        let interact = if moves.is_empty() { Value::Null } else { crate::glb_gear::interact(&rides, &st.gear) };
        let mut k = Kind { mats: names.mats, texs: names.texs, moves, interact, sway, ..Kind::default() };
        if quick && whole.nt() > 0 {
            k.mats.insert(FAR.into(), far(false));
            k.lods = vec![Lod { mesh: body, err: 0.0 }, Lod { mesh: crude, err: 2.0 }];
        } else if whole.nt() > 0 {
            k.levels(whole);
            if body.nt() > 0 {
                k.lods[0].mesh = body;
            }
        }
        k.seal();
        Ok(k)
    }

    fn levels(&mut self, whole: Mesh) {
        let nt = whole.nt();
        let leafy = crate::thin::leafy(&whole);
        let plain = painted(&whole, self, leafy);
        let (mut want, mut last) = (nt / 4, 0f32);
        let pictured: Vec<bool> = whole.mats.iter().map(|m| self.mats.get(m).is_some_and(|m| m.base_tex.is_some() || m.normal_tex.is_some())).collect();
        let (mut with, mut all) = (0f32, 1e-9f32);
        for t in 0..nt {
            let a = len(whole.face_normal(t));
            all += a;
            with += if pictured[whole.tri_mat[t] as usize] { a } else { 0.0 };
        }
        let shown = with / all;
        self.lods.push(Lod { mesh: whole, err: 0.0 });
        while want >= LEAST[leafy as usize] {
            let rich = want > PLAIN;
            let mesh = crate::thin::thin(if rich { &self.lods[0].mesh } else { &plain }, want);
            let least = self.lods.last().map_or(0, |l| l.mesh.nt());
            if mesh.nt() == 0 || mesh.nt() * 10 > least * 8 {
                want /= 4;
                continue;
            }
            let worn = if rich { 0.0 } else { FLAT * shown };
            let gone = if leafy { off(&plain, &mesh, 0.9) } else { off(&plain, &mesh, 0.985).max(off(&mesh, &plain, 0.985)) };
            last = gone.max(last * 1.2).max(worn).max(1e-4);
            self.lods.push(Lod { mesh, err: last });
            want /= 4;
        }
        for (name, two) in [(FAR, false), (LEAF, true)] {
            if self.lods.iter().any(|l| l.mesh.mats.iter().any(|m| m == name)) {
                self.mats.insert(name.into(), far(two));
            }
        }
    }

    fn seal(&mut self) {
        let mut h = Hash::default();
        self.put(&mut h);
        self.mark = h.end();
        (self.wide, self.high) = self.lods.first().map_or((0.0, 0.0), |l| { let (lo, hi) = l.mesh.bounds(); (dist(lo, hi), hi[1] - lo[1]) });
    }

    pub fn pick(&self, err: f32) -> usize {
        self.lods.iter().rposition(|l| l.err <= err).unwrap_or(0)
    }

    fn put(&self, s: &mut impl Sink) {
        s.word(self.mats.len() as u32);
        self.mats.iter().for_each(|(k, m)| { s.text(k); m.put(s); });
        s.word(self.texs.len() as u32);
        self.texs.iter().for_each(|(k, t)| { s.text(k); t.put(s); });
        s.word(self.lods.len() as u32);
        self.lods.iter().for_each(|l| { l.err.put(s); l.mesh.put(s); });
        s.word(self.moves.len() as u32);
        for m in &self.moves {
            s.text(&m.name);
            m.mesh.put(s);
        }
        s.text(&self.interact.to_string());
        s.word(self.sway as u32);
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut o = Out::default();
        self.put(&mut o);
        o.0
    }

    pub fn read(b: &[u8]) -> Option<Kind> {
        let mut r = In(b);
        let n = r.word()?;
        let mats = (0..n).map(|_| Some((r.text()?, Pack::get(&mut r)?))).collect::<Option<_>>()?;
        let n = r.word()?;
        let texs = (0..n).map(|_| Some((r.text()?, Pack::get(&mut r)?))).collect::<Option<_>>()?;
        let n = r.word()?;
        let lods = (0..n).map(|_| Some(Lod { err: f32::get(&mut r)?, mesh: Mesh::get(&mut r)? })).collect::<Option<_>>()?;
        let n = r.word()?;
        let moves = (0..n).map(|_| Some(Move { name: r.text()?, mesh: Mesh::get(&mut r)? })).collect::<Option<_>>()?;
        let interact = serde_json::from_str(&r.text()?).ok()?;
        let sway = r.word()? != 0;
        let mut k = Kind { mats, texs, lods, moves, interact, sway, ..Kind::default() };
        k.seal();
        Some(k)
    }
}
