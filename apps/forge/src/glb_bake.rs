use crate::digest::{Hash, Pack, Sink};
use crate::solid::Memo;
use crate::stage::{Mat, Obj, Stage, Tex};
use engine_api::ApiError;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub mod lost;
mod sheet;
mod skin;

pub static LIVE: AtomicBool = AtomicBool::new(false);

type Done = (Option<Stage>, Vec<String>);

const MOST: u32 = if cfg!(target_arch = "wasm32") { 1024 } else { 2048 };
const TILE: (u32, f32) = (512, 0.16);

static SHEETS: Memo<Arc<sheet::Sheet>> = Memo::new();
static TILES: Memo<[Arc<Tex>; 3]> = Memo::new();

pub fn trim() {
    SHEETS.trim(2);
    TILES.trim(2);
}

fn stocked(m: &Mat) -> bool {
    m.params.get("stock.on").and_then(|v| v.first()).is_some_and(|x| *x > 1.5)
}

pub(crate) fn overlaps(m: &Mesh, keep: &dyn Fn(usize) -> bool) -> bool {
    const N: usize = 512;
    let mut owner = vec![u32::MAX; N * N];
    let (mut twice, mut all) = (0usize, 0usize);
    for t in (0..m.nt()).filter(|t| keep(*t)) {
        let p = m.tri(t).map(|v| m.uv[v]);
        if p.iter().flatten().any(|x| !(-1e-4..=1.0001).contains(x)) {
            return true;
        }
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area.abs() < 1e-12 {
            if len(m.face_normal(t)) > 1e-12 {
                twice += 1;
                all += 1;
            }
            continue;
        }
        let q = p.map(|u| u.map(|x| x * N as f32));
        let r = |k: usize| (q.iter().map(|c| c[k]).fold(f32::MAX, f32::min).floor().max(0.0) as usize, (q.iter().map(|c| c[k]).fold(0f32, f32::max).ceil() as usize).min(N));
        let ((x0, x1), (y0, y1)) = (r(0), r(1));
        for y in y0..y1 {
            for x in x0..x1 {
                let c = [x as f32 + 0.5, y as f32 + 0.5];
                let e = |a: V2, b: V2| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * area.signum();
                if e(q[0], q[1]) > 0.0 && e(q[1], q[2]) > 0.0 && e(q[2], q[0]) > 0.0 {
                    all += 1;
                    let o = &mut owner[y * N + x];
                    twice += (*o != u32::MAX) as usize;
                    *o = t as u32;
                }
            }
        }
    }
    twice * 50 > all.max(1)
}

pub fn mean(t: &Tex) -> V3 {
    let lut = crate::color::lut();
    let step = (t.px.len() / 4 / 4096).max(1);
    let (mut s, mut n) = ([0f32; 3], 0f32);
    for p in t.px.chunks_exact(4).step_by(step) {
        let c = [p[0], p[1], p[2]].map(|x| if t.srgb { lut[x as usize] } else { x as f32 / 255.0 });
        s = add(s, c);
        n += 1.0;
    }
    mul(s, 1.0 / n.max(1.0)).map(|x| x.max(0.004))
}

struct Group {
    own: Mesh,
    users: Vec<(String, u16, bool)>,
}

fn alike(a: &Mesh, b: &Mesh, layers: &[engine_core_trace::Layer]) -> bool {
    if a.nv() != b.nv() || a.idx != b.idx || a.uv != b.uv || a.uv2 != b.uv2 {
        return false;
    }
    let (lo, hi) = a.bounds();
    let tol = dist(lo, hi) * 1e-4;
    let (up, high) = (layers.iter().any(|l| l.kind == 4), layers.iter().any(|l| matches!(l.kind, 3 | 5)));
    (0..a.nv()).all(|v| (!up || (a.nrm[v][1] - b.nrm[v][1]).abs() < 0.01) && (!high || (a.pos[v][1] - b.pos[v][1]).abs() < tol))
        && a.idx.chunks_exact(3).all(|t| [(0, 1), (1, 2), (2, 0)].iter().all(|(i, j)| { let e = |m: &Mesh| dist(m.pos[t[*i] as usize], m.pos[t[*j] as usize]); (e(a) - e(b)).abs() < tol }))
}

fn gather(st: &Stage, users: Vec<(String, u16)>, layers: &[engine_core_trace::Layer]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    let mut at: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (id, slot) in users {
        let ob = &st.objs[&id];
        let mut own = crate::wear::part(&ob.mesh, slot);
        let at0 = ob.places()[0];
        own.transform(at0);
        let odd = at0.det() < 0.0;
        let same = at.entry((own.nt() as u64) << 32 | own.nv() as u64).or_default();
        match same.iter().find(|k| alike(&out[**k].own, &own, layers)) {
            Some(k) => out[*k].users.push((id, slot, odd)),
            None => {
                same.push(out.len());
                out.push(Group { own, users: vec![(id, slot, odd)] });
            }
        }
    }
    out
}

fn relay(ob: &mut Obj, (slot, odd): (u16, bool), uvs: &[[V2; 3]]) {
    let (m, mut k) = (&ob.mesh, 0);
    let corner: Vec<[V2; 3]> = (0..m.nt()).map(|t| if m.tri_mat[t] == slot { k += 1; let [a, b, c] = uvs[k - 1]; if odd { [a, c, b] } else { [a, b, c] } } else { m.tri(t).map(|v| m.uv[v]) }).collect();
    ob.mesh = crate::cmd_uv::rebuild(m, &(0..m.nt() as u32).collect::<Vec<_>>(), &corner, false);
}

fn metric(m: &Mesh) -> Vec<[V2; 3]> {
    let (mut flat, mut real) = (0f64, 0f64);
    for t in 0..m.nt() {
        let q = m.tri(t).map(|v| m.uv[v]);
        flat += (((q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1])) as f64).abs();
        real += len(m.face_normal(t)) as f64;
    }
    if (0.25..4.0).contains(&(flat / real.max(1e-20))) {
        return (0..m.nt()).map(|t| m.tri(t).map(|v| m.uv[v])).collect();
    }
    let (lo, hi) = m.bounds();
    let (mid, size) = (mul(add(lo, hi), 0.5), sub(hi, lo));
    (0..m.nt()).map(|t| {
        let n = m.face_normal(t).map(f32::abs);
        let k = (0..3).max_by(|a, b| n[*a].total_cmp(&n[*b])).unwrap_or(0);
        let (a, b) = ((k + 1) % 3, (k + 2) % 3);
        let (u, v) = if size[a] > size[b] { (b, a) } else { (a, b) };
        m.tri_pos(t).map(|p| [p[u] - mid[u], p[v] - mid[v]])
    }).collect()
}

fn attach(st: &mut Stage, name: &str, m: &mut Mat, maps: [(&str, Option<Arc<Tex>>); 3]) {
    for (k, t) in maps {
        let Some(t) = t else { continue };
        let id = format!("{name}{}{k}", crate::glb_pic::BAKED);
        st.texs.insert(id.clone(), t);
        match k {
            "base" => (m.base_tex, m.base) = (Some(id), [1.0, 1.0, 1.0, m.base[3]]),
            "normal" => { m.normal_tex = Some(id); m.put("surf.normal", 1.0) }
            _ => {
                m.data_tex = Some(id);
                m.put("surf.rough_map", 1.0);
                m.put("surf.metal", 1.0);
            }
        }
    }
}

fn thick(groups: &[Group], t: Option<&Tex>) -> f32 {
    let Some(t) = t else { return 0.0 };
    groups.iter().map(|g| {
        let (mut flat, mut real) = (0f32, 1e-12f32);
        for k in 0..g.own.nt() {
            let q = g.own.tri(k).map(|v| g.own.uv[v]);
            flat += ((q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1])).abs();
            real += len(g.own.face_normal(k));
        }
        (flat / real * t.w as f32 * t.h as f32).sqrt()
    }).fold(0.0, f32::max)
}

fn by_vertex(st: &mut Stage, mt: &mut Mat, groups: &[Group]) {
    let avg = mt.base_tex.as_ref().and_then(|t| st.texs.get(t)).map_or([1.0; 3], |t| mean(t));
    let layers = mt.layers();
    let cols: Vec<Vec<V3>> = groups.iter().map(|g| crate::par::rows(g.own.nv().div_ceil(4096) as u32, &|r| {
        (r as usize * 4096..((r as usize + 1) * 4096).min(g.own.nv())).map(|v| layers.iter().fold([mt.base[0], mt.base[1], mt.base[2]], |c, l| {
            let k = l.at_n(g.own.pos[v], g.own.nrm[v]) * l.mix;
            [0, 1, 2].map(|i| c[i] + (l.color[i] / avg[i] - c[i]) * k)
        })).collect::<Vec<_>>()
    }).into_iter().flatten().collect()).collect();
    let peak = cols.iter().flatten().fold([1e-4f32; 3], |m, c| vmax(m, *c));
    for (g, col) in groups.iter().zip(&cols) {
        for (id, slot, _) in &g.users {
            let Some(m) = st.objs.get_mut(id).map(|o| &mut o.mesh) else { continue };
            let mut hot = vec![false; m.nv()];
            (0..m.nt()).filter(|t| m.tri_mat[*t] == *slot).for_each(|t| m.tri(t).iter().for_each(|v| hot[*v] = true));
            for (v, c) in (0..m.nv()).filter(|v| hot[*v]).zip(col) {
                let old = m.col[v];
                m.col[v] = [0, 1, 2, 3].map(|k| if k == 3 { old[3] } else { ((c[k] / peak[k]).clamp(0.0, 1.0) * old[k] as f32 + 0.5) as u8 });
            }
        }
    }
    mt.base = [peak[0], peak[1], peak[2], mt.base[3]];
}

fn by_sheet(st: &mut Stage, (name, new): (&str, &str), mt: &mut Mat, mut groups: Vec<Group>, want: u32, warn: &mut Vec<String>) {
    let layers = mt.layers();
    let on = mt.params.get("stock.on").map_or(0, |v| v[0] as u8);
    if on > 2 {
        for g in &mut groups {
            let (lo, hi) = g.own.bounds();
            g.own.transform(Xf::translate(mul(add(lo, hi), -0.5)));
        }
    }
    let map = |t: &Option<String>| t.as_ref().and_then(|t| st.texs.get(t)).cloned();
    let own = thick(&groups, map(&mt.base_tex).or(map(&mt.normal_tex)).as_deref());
    let need = if on > 2 { 1.0 / skin::Ware::of(mt).finest() } else { layers.iter().filter(|l| l.kind < 4).map(|l| l.scale * 15.6).fold(own.max(if on == 2 { 200.0 } else { 20.0 }), f32::max) };
    let most = if want > 0 { want.clamp(64, 8192) } else if own > 0.0 { MOST * 2 } else { MOST };
    let mut h = Hash::default();
    Pack::put(&*mt, &mut h);
    [&mt.base_tex, &mt.normal_tex, &mt.data_tex, &mt.emit_tex].into_iter().flatten().for_each(|t| h.text(&format!("{:?}", st.texs.digest_of(t))));
    h.text(&format!("{need}|{most}|{want}"));
    groups.iter().for_each(|g| g.own.put(&mut h));
    let meshes: Vec<Mesh> = groups.iter_mut().map(|g| std::mem::take(&mut g.own)).collect();
    let s = SHEETS.of(h.end(), || Arc::new(sheet::paint(st, &meshes, &sheet::Ask { mat: mt, dense: need, most, fixed: want > 0 })));
    if s.dense < need * 0.35 {
        warn.push(format!("{}: its pattern is baked at {:.1} mm per pixel over {:.1} m², so the finest detail is lost. Raise bake_size (now {most}) in file.save, or split the surface into several materials", lost::named(name, &groups.iter().flat_map(|g| g.users.iter().map(|u| u.0.clone())).collect::<Vec<_>>()), 1000.0 / s.dense, meshes.iter().map(Mesh::area).sum::<f64>()));
    }
    attach(st, new, mt, [("base", Some(s.base.clone())), ("normal", s.normal.clone()), ("data", s.data.clone())]);
    if on > 2 && mt.num("surf.aniso") > 0.0 {
        mt.put("surf.aniso_map", 2.0);
    }
    mt.emit_tex = None;
    if let Some((t, peak)) = &s.emit {
        let id = format!("{new}{}emit", crate::glb_pic::BAKED);
        st.texs.insert(id.clone(), t.clone());
        mt.emit_tex = Some(id);
        let _ = mt.set("surf.emit_rgb", &[*peak; 3]);
    }
    for (g, uv) in groups.iter().zip(&s.uvs) {
        for (id, slot, odd) in &g.users {
            if let Some(ob) = st.objs.get_mut(id) {
                relay(ob, (*slot, *odd), uv);
                if on == 2 && ob.mesh.mats.len() == 1 {
                    ob.mesh.uv2.clear();
                }
            }
        }
    }
}

fn by_tile(st: &mut Stage, new: &str, mt: &mut Mat, groups: &[Group]) {
    let mut h = Hash::default();
    Pack::put(&*mt, &mut h);
    let maps = TILES.of(h.end(), || sheet::tile(mt, TILE.0, TILE.1));
    for g in groups {
        let uvs: Vec<[V2; 3]> = metric(&g.own).into_iter().map(|c| c.map(|p| p.map(|x| x / TILE.1))).collect();
        for (id, slot, odd) in &g.users {
            if let Some(ob) = st.objs.get_mut(id) {
                relay(ob, (*slot, *odd), &uvs);
            }
        }
    }
    let [base, normal, data] = maps;
    attach(st, new, mt, [("base", Some(base)), ("normal", Some(normal)), ("data", Some(data))]);
}

fn coarse(groups: &[Group], layers: &[engine_core_trace::Layer]) -> f32 {
    let (area, n) = groups.iter().fold((0f64, 0usize), |s, g| (s.0 + g.own.area(), s.1 + g.own.nt()));
    (area / n.max(1) as f64 * 2.3).sqrt() as f32 * layers.iter().filter(|l| l.kind < 4).map(|l| l.scale).fold(0.1f32, f32::max)
}

fn paint(st: &Stage, ids: &[String], rest: &[String], want: u32, pick: &dyn Fn(&Mat) -> bool) -> Result<Done, ApiError> {
    let mut by: BTreeMap<String, Vec<(String, u16)>> = BTreeMap::new();
    for id in ids {
        let m = &st.obj(id)?.mesh;
        let mut used = vec![false; m.mats.len()];
        m.tri_mat.iter().for_each(|k| used[*k as usize] = true);
        for (k, n) in m.mats.iter().enumerate().filter(|(k, _)| used[*k]) {
            by.entry(n.clone()).or_default().push((id.clone(), k as u16));
        }
    }
    by.retain(|n, _| st.mats.get(n).is_some_and(pick));
    if by.is_empty() {
        return Ok((None, Vec::new()));
    }
    let (mut out, mut warn) = (crate::budget::husk(st), Vec::new());
    for id in ids.iter().chain(rest) {
        out.objs.insert(id.clone(), st.obj(id)?.clone());
    }
    for (name, users) in by {
        let mut mt = st.mat(&name);
        let layers = mt.layers();
        let varied = layers.iter().any(|l| l.kind > 2) && users.iter().any(|(id, _)| { let at = st.objs[id].places(); at.iter().any(|x| (x.t[1] - at[0].t[1]).abs() > 1e-3 || (x.y[1] - at[0].y[1]).abs() > 1e-3) });
        if varied {
            warn.push(format!("{}: its pattern depends on height or direction, but placed copies share one baked texture, so every copy looks like the first. Build them as separate objects if they must differ", lost::named(&name, &users.iter().map(|u| u.0.clone()).collect::<Vec<_>>())));
        }
        let slots = users.clone();
        let groups = gather(st, users, &layers);
        let new = if rest.iter().any(|i| st.objs[i].mesh.mats.contains(&name)) { format!("{name}·baked") } else { name.clone() };
        let steep = coarse(&groups, &layers);
        let tiled = !stocked(&mt) && [&mt.base_tex, &mt.normal_tex, &mt.data_tex, &mt.emit_tex].into_iter().any(Option::is_some) && groups.iter().any(|g| overlaps(&g.own, &|_| true));
        let fits = layers.iter().all(|l| l.emit <= 0.0 && l.rough < 0.0 && l.metal < 0.0);
        if stocked(&mt) && skin::Ware::of(&mt).tiles() {
            by_tile(&mut out, &new, &mut mt, &groups);
        } else if !stocked(&mt) && fits && (steep < 0.12 || tiled && steep < 0.5) {
            by_vertex(&mut out, &mut mt, &groups);
        } else {
            by_sheet(&mut out, (&name, &new), &mut mt, groups, want, &mut warn);
        }
        mt.params.retain(|k, _| !k.starts_with("pat") && !k.starts_with("stock."));
        out.mats.insert(new.clone(), mt);
        if new != name {
            for (id, slot) in slots {
                if let Some(o) = out.objs.get_mut(&id) {
                    o.mesh.mats[slot as usize] = new.clone();
                }
            }
        }
    }
    Ok((Some(out), warn))
}

pub fn dress(st: &Stage, ids: &[String], want: u32) -> Result<Done, ApiError> {
    paint(st, ids, &[], want, &stocked)
}

pub fn prepare(st: &Stage, ids: &[String], want: u32) -> Result<Done, ApiError> {
    paint(st, ids, &[], want, &|m| !m.layers().is_empty())
}

pub fn settle(st: &mut Stage, ids: &[String]) -> Result<(), ApiError> {
    let rest: Vec<String> = st.objs.keys().filter(|k| !ids.contains(k)).cloned().collect();
    if let (Some(mut out), _) = paint(st, ids, &rest, 0, &|m| stocked(m) || !m.layers().is_empty())? {
        for id in ids {
            if let Some(o) = out.objs.remove(id) {
                st.objs.insert(id.clone(), o);
            }
        }
        (st.mats, st.texs) = (out.mats, out.texs);
    }
    Ok(())
}

pub fn shown(st: &Stage, ids: &[String], still: &dyn Fn(&str) -> bool) -> Option<Stage> {
    let (own, rest): (Vec<String>, Vec<String>) = ids.iter().filter(|i| st.objs.contains_key(*i)).cloned().partition(|i| !still(i));
    paint(st, &own, &rest, 0, &stocked).ok()?.0
}
