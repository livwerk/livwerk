use crate::args;
use crate::stage::stage;
use crate::tnoise::{h01, sm};
use engine_api::{Registry, json};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, noise};
use std::collections::HashMap;

#[path = "shade_adapt.rs"]
mod adapt;

const RAYS: u32 = 56;

pub fn refine(m: &mut Mesh, most: f32, limit: usize) {
    for _ in 0..7 {
        if split(m, limit, &|m, a, b| dist(m.pos[a as usize], m.pos[b as usize]) > most).is_none() {
            return;
        }
    }
}

pub fn split(m: &mut Mesh, limit: usize, long: &dyn Fn(&Mesh, u32, u32) -> bool) -> Option<HashMap<(u32, u32), u32>> {
    let mut mids: HashMap<(u32, u32), u32> = HashMap::new();
    {
        let cuts: usize = (0..m.nt()).map(|t| { let v = m.tri(t).map(|x| x as u32); (0..3).filter(|i| long(m, v[*i], v[(*i + 1) % 3])).count() }).sum();
        if cuts == 0 || m.nt() + cuts > limit {
            return None;
        }
        let nt = m.nt();
        let (idx, mats) = (std::mem::take(&mut m.idx), std::mem::take(&mut m.tri_mat));
        for t in 0..nt {
            let v = [idx[t * 3], idx[t * 3 + 1], idx[t * 3 + 2]];
            let k = mats[t];
            let mut e = [None; 3];
            for i in 0..3 {
                let (a, b) = (v[i], v[(i + 1) % 3]);
                if long(m, a, b) {
                    let key = (a.min(b), a.max(b));
                    let id = *mids.entry(key).or_insert_with(|| m.push_mix(&[(key.0, 0.5), (key.1, 0.5)]));
                    e[i] = Some(id);
                }
            }
            match e {
                [None, None, None] => m.push_tri(v[0], v[1], v[2], k),
                [Some(a), Some(b), Some(c)] => {
                    m.push_tri(v[0], a, c, k);
                    m.push_tri(a, v[1], b, k);
                    m.push_tri(c, b, v[2], k);
                    m.push_tri(a, b, c, k);
                }
                _ => {
                    let n = e.iter().flatten().count();
                    let s = if n == 1 { e.iter().position(|x| x.is_some()).unwrap_or(0) } else { (e.iter().position(|x| x.is_none()).unwrap_or(0) + 1) % 3 };
                    let r = [v[s], v[(s + 1) % 3], v[(s + 2) % 3]];
                    let a = e[s].unwrap_or(r[0]);
                    if n == 1 {
                        m.push_tri(r[0], a, r[2], k);
                        m.push_tri(a, r[1], r[2], k);
                    } else {
                        let b = e[(s + 1) % 3].unwrap_or(r[1]);
                        m.push_tri(a, r[1], b, k);
                        if dist(m.pos[r[0] as usize], m.pos[b as usize]) < dist(m.pos[a as usize], m.pos[r[2] as usize]) {
                            m.push_tri(r[0], a, b, k);
                            m.push_tri(r[0], b, r[2], k);
                        } else {
                            m.push_tri(r[0], a, r[2], k);
                            m.push_tri(a, b, r[2], k);
                        }
                    }
                }
            }
        }
    }
    Some(mids)
}

pub fn register(reg: &mut Registry) {
    reg.command("stage.shade", "一次给许多物体做收尾:挨着别的东西的地方、缝里自动发暗(存在顶点色里,不占贴图),旧料的棱边磨亮、凹处积灰", |ctx, a| {
        let st = stage(ctx);
        let ids = st.pick(&args::strs(a, "ids"))?;
        let st = &mut *st;
        let light = |o: &crate::stage::Obj| !o.mesh.mats.is_empty() && o.mesh.mats.iter().all(|m| st.mats.peek(m).is_some_and(|m| m.alpha == crate::stage::Alpha::Blend || m.num("surf.transmit") > 0.05 || m.rgb("surf.emit_rgb").iter().any(|x| *x > 0.01)));
        let near: std::collections::BTreeSet<String> = args::strs(a, "among").into_iter().collect();
        let skip = args::strs(a, "skip");
        let apart = !near.is_empty() || args::b(a, "sparse", false);
        let ids: Vec<String> = ids.into_iter().filter(|i| !skip.contains(i) && st.objs.peek(i).is_some_and(|o| o.mesh.nt() > 0 && !(apart && light(o)))).collect();
        let around: Vec<(&String, &crate::stage::Obj)> = st.objs.iter().filter(|x| !light(x.1) && !skip.contains(x.0) && (near.is_empty() || near.contains(x.0))).collect();
        let spare = if apart { 1500 } else { 3000 };
        let n = args::u(a, "samples", if apart { 56 } else { 20 }).clamp(4, 128);
        let card = crate::shut::device(ids.iter().map(|i| st.objs[i].mesh.nv()).sum(), n);
        let how = format!("{:?}|{:?}|{:?}|{:?}|{apart}|{spare}|{}", a["amount"], a["samples"], a["slack"], a["coarse"], card.as_deref().unwrap_or_default());
        if !around.iter().any(|x| x.1.mesh.nt() > 0) { return Ok(json!({"objects": 0})); }
        let wear = |k: &str| a["wear"][k].as_f64().unwrap_or(0.0) as f32;
        let keys = crate::shade_memo::keys(st, &ids, &around, &how, wear);
        let had = crate::par::rows(ids.len() as u32, &|i| crate::shade_memo::had(keys[i as usize].key));
        let near = if had.contains(&None) { crate::shade_memo::round(st, &around, |_| 0) } else { None };
        if near.is_none() && had.contains(&None) {
            return Ok(json!({"objects": 0}));
        }
        let none = crate::rays::Around::default().bare();
        let near = near.as_ref().unwrap_or(&none);
        let amount = args::f(a, "amount", 0.8).clamp(0.0, 1.0);
        let fast = card.is_some();
        let casts = [n, n.min(20)].map(|n| std::sync::LazyLock::new(move || crate::shut::Shut::new(near, n, false, fast)));
        let mut verts = 0;
        let own: Vec<(Mesh, engine_core_mesh::Xf)> = ids.iter().map(|id| Ok((st.obj(id)?.mesh.clone(), st.obj(id)?.places()[0]))).collect::<Result<_, engine_api::ApiError>>()?;
        let slack = args::f(a, "slack", 0.0);
        let coarse = args::f(a, "coarse", 1.0).max(1.0);
        let done = crate::par::rows(ids.len() as u32, &|i| {
            if let Some(d) = &had[i as usize] {
                return (**d).clone();
            }
            let (mut mesh, place) = own[i as usize].clone();
            let local = keys[i as usize].local;
            let (one, reach) = (local.size, local.reach);
            let edge = one / 45.0;
            let nt = mesh.nt();
            let cast = &casts[(apart && nt >= 60_000) as usize];
            let old: Vec<f32> = mesh.mats.iter().map(|k| a["wear"][k].as_f64().unwrap_or(0.0) as f32).collect();
            let cache = keys[i as usize].samples();
            let few = mesh.nv() < 4096 && had.iter().filter(|h| h.is_none()).count() > 6;
            let shut = |l: &[(V3, V3)]| cache.many(l, |l| {
                let probes = l.iter().map(|(p, nn)| engine_core_trace::reel::Probe { o: local.origin(*p, *nn), n: *nn, reach, phase: if apart { 0.0 } else { h01((p[0] * 7919.0) as i32, (p[1] * 7919.0) as i32, (p[2] * 7919.0) as i32, 7) * 6.283 }, who: u32::MAX }).collect();
                cast.open(probes, few).into_iter().map(|open| sm(0.08, 0.95, 1.0 - open) * amount).collect()
            });
            let bare = |w: &Mesh, v: usize| (w.pos[v], norm_or(w.nrm[v], Y));
            let ao = if !apart && nt < 60_000 && coarse < 20.0 && (amount > 0.0 || old.iter().any(|k| *k > 0.0)) {
                adapt::refine(&mut mesh, place, &keys[i as usize], edge * coarse, nt * 2 + spare, &old, &shut)
            } else { Vec::new() };
            let tone = |p: V3, shut: f32, k: f32, conv: f32| -> [f32; 3] {
                if k <= 0.0 {
                    return [1.0 - shut * 0.72, 1.0 - shut * 0.75, 1.0 - shut * 0.78];
                }
                let q = 0.5 + 0.7 * noise::fbm(mul(p, 26.0 / one.max(1e-6)), 4, 2.0, 0.55, 3);
                let rub = sm(0.12, 0.6, conv) * sm(0.25, 0.65, q);
                let dirt = sm(0.1, 0.6, -conv).max(shut) * (0.7 + 0.3 * q);
                let base = 1.0 - 0.26 * k * (1.0 - rub);
                [0.68, 0.76, 0.86].map(|c| (base * (1.0 - dirt * c)).clamp(0.0, 1.0))
            };
            let placed = |m: &Mesh| { let mut w = m.clone(); w.transform(place); w };
            if apart && nt < 60_000 {
                crate::flip::flip(&mut mesh);
            }
            let mut w = placed(&mesh);
            let mut worn = vec![0f32; mesh.nv()];
            for t in 0..mesh.nt() {
                for v in mesh.tri(t) {
                    worn[v] = old.get(mesh.tri_mat[t] as usize).copied().unwrap_or(0.0);
                }
            }
            let mut conv = if old.iter().any(|x| *x > 0.0) { crate::bake2::convexity_even(&w, (one * 0.02).max(1e-5), 1) } else { vec![0.0; mesh.nv()] };
            let vast = apart && nt >= 60_000 && worn.iter().all(|x| *x <= 0.0);
            let mut col: Vec<[f32; 3]> = if vast { crate::dim::dims(&[(&w, reach)], &|_, l| shut(&l.iter().map(|v| bare(&w, *v)).collect::<Vec<_>>())).remove(0).into_iter().map(|s| [1.0 - s * 0.72, 1.0 - s * 0.75, 1.0 - s * 0.78]).collect() } else {
                let rest = shut(&(ao.len().min(w.nv())..w.nv()).map(|v| bare(&w, v)).collect::<Vec<_>>());
                ao.iter().take(w.nv()).chain(&rest).enumerate().map(|(v, s)| tone(w.pos[v], *s, worn[v], conv[v])).collect()
            };
            if apart && nt < 60_000 && coarse < 20.0 {
                let area: f32 = (0..w.nt()).map(|t| { let p = w.tri_pos(t); len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) * 0.5 }).sum();
                let thick = area / (3.1416 * one.max(1e-6));
                let least = edge.max(slack * 40.0);
                let mut seen: HashMap<(u32, u32), [f32; 3]> = HashMap::new();
                for _ in 0..8 {
                    let class = engine_core_mesh::topo::weld(&w.pos, 0.0).class;
                    let spot = |a: u32, b: u32| { let (a, b) = (class[a as usize], class[b as usize]); (a.min(b), a.max(b)) };
                    let ends = |t: usize| { let v = w.tri(t).map(|x| x as u32); [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])].map(|(a, b)| (a.min(b), a.max(b))) };
                    let far = |e: &(u32, u32)| dist(w.pos[e.0 as usize], w.pos[e.1 as usize]);
                    let mut edges: Vec<(u32, u32)> = (0..w.nt()).flat_map(ends).filter(|e| far(e) > least).collect();
                    edges.sort_unstable();
                    edges.dedup();
                    let fresh: Vec<(u32, u32)> = edges.iter().filter(|e| !seen.contains_key(e)).copied().collect();
                    let spots: Vec<(V3, V3)> = fresh.iter().map(|(a, b)| (mul(add(w.pos[*a as usize], w.pos[*b as usize]), 0.5), norm_or(add(w.nrm[*a as usize], w.nrm[*b as usize]), Y))).collect();
                    let dark = shut(&spots);
                    for ((e, (p, _)), s) in fresh.iter().zip(&spots).zip(dark) {
                        let (i, j) = (e.0 as usize, e.1 as usize);
                        seen.insert(*e, tone(*p, s, (worn[i] + worn[j]) * 0.5, (conv[i] + conv[j]) * 0.5));
                    }
                    let mut long: HashMap<(u32, u32), f32> = HashMap::new();
                    for t in 0..w.nt() {
                        let [a, b, c] = w.tri_pos(t);
                        let twice = len(cross(sub(b, a), sub(c, a)));
                        for e in ends(t) {
                            let Some(mid) = seen.get(&e) else { continue };
                            let span = far(&e);
                            if span <= least { continue; }
                            let (p, q) = (col[e.0 as usize], col[e.1 as usize]);
                            let residual = (0..3).map(|k| (mid[k] - (p[k] + q[k]) * 0.5).abs()).fold(0f32, f32::max);
                            let most = 0.07 * coarse.sqrt() * (one * 0.25 / span.min(thick * 2.5).max(1e-6)).clamp(1.0, 3.0);
                            if residual <= most { continue; }
                            let width = twice / span;
                            let support = (width / least.min(span * 0.16)).clamp(0.0, 1.0);
                            let weight = 0.60 + 0.40 * support.sqrt();
                            let bad = residual * weight / most;
                            if bad > 1.0 {
                                let s = long.entry(spot(e.0, e.1)).or_insert(0.0);
                                *s = s.max(bad);
                            }
                        }
                    }
                    let mut worst: Vec<(f32, (u32, u32))> = long.into_iter().map(|(e, s)| (s, e)).collect();
                    worst.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
                    let room = (nt * 3 / 2 + spare).saturating_sub(mesh.nt()) / 2;
                    let cut: std::collections::HashSet<(u32, u32)> = worst.into_iter().take(room).map(|x| x.1).collect();
                    let Some(mids) = split(&mut mesh, nt * 2 + spare, &|_, a, b| cut.contains(&spot(a, b))) else { break };
                    col.resize(mesh.nv(), [1.0; 3]);
                    worn.resize(mesh.nv(), 0.0);
                    conv.resize(mesh.nv(), 0.0);
                    for (e, k) in &mids {
                        let (i, j, k) = (e.0 as usize, e.1 as usize, *k as usize);
                        (worn[k], conv[k]) = ((worn[i] + worn[j]) * 0.5, (conv[i] + conv[j]) * 0.5);
                        col[k] = seen.get(e).copied().unwrap_or([0, 1, 2].map(|c| (col[i][c] + col[j][c]) * 0.5));
                    }
                    crate::flip::flip(&mut mesh);
                    w = placed(&mesh);
                }
            }
            cache.save();
            (mesh, col)
        });
        for (k, d) in done.iter().enumerate().filter(|x| had[x.0].is_none()) {
            crate::shade_memo::keep(keys[k].key, std::sync::Arc::new(d.clone()));
        }
        for (id, (mesh, col)) in ids.iter().zip(done) {
            verts += col.len();
            let ob = st.obj_mut(id)?;
            let mats = std::mem::take(&mut ob.mesh.mats);
            ob.mesh = Mesh { mats, ..mesh };
            for (x, c) in ob.mesh.col.iter_mut().zip(&col) {
                (0..3).for_each(|i| x[i] = (x[i] as f32 * c[i] + 0.5) as u8);
            }
        }
        Ok(json!({"objects": ids.len(), "verts": verts}))
    })
    .opt("ids", "string | string[]", "全部", "哪些物体")
    .opt("amount", "number", "0.8", "挨着东西的地方发暗多少(0 … 1)")
    .opt("wear", "Record<string, number>", "无", "哪些材质算旧料、有多旧(0 … 1)")
    .opt("samples", "number", "20(sparse 时 56)", "每个顶点几条光线")
    .opt("sparse", "boolean", "给了 among 就是 true", "只在明暗变得快的地方切细,面少得多;false = 处处切得一样细")
    .opt("slack", "number", "0", "形状允许差多少(米):越大,为了明暗多切的面越少")
    .opt("coarse", "number", "1", "明暗可以粗几倍:越大切得越少,20 以上不切,只刷现有的顶点")
    .opt("among", "string[]", "全部", "只看这几个物体(含 ids 自己):切多细、多暗都和场景里别的东西无关")
    .opt("skip", "string[]", "没有", "这几个不算:贴在面上的薄片")
    .ret("{objects: number, verts?: number}")
    .example(r#"{"amount": 0.8}"#);

    reg.command("stage.contact", "挨着别的零件的地方发暗:乘在顶点色上,网格不变(实例不乘,每一份挨着的东西不一样)", |ctx, a| {
        let st = stage(ctx);
        let near = args::strs(a, "among");
        let skip = args::strs(a, "skip");
        let units: Vec<Vec<String>> = a["units"].as_array().into_iter().flatten().map(|u| u.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()).collect();
        let sheer: std::collections::BTreeSet<String> = st.objs.iter().filter(|x| x.1.mesh.mats.iter().any(|m| st.mats.peek(m).is_some_and(|m| m.alpha != crate::stage::Alpha::Opaque || m.num("surf.transmit") > 0.05))).map(|x| x.0.clone()).collect();
        let around: Vec<(&String, &crate::stage::Obj)> = st.objs.iter().filter(|x| !sheer.contains(x.0) && !skip.contains(x.0) && (near.is_empty() || near.contains(x.0))).collect();
        let whose: Vec<u32> = around.iter().map(|x| units.iter().position(|l| l.contains(x.0)).map_or(u32::MAX, |k| k as u32)).collect();
        let spots = crate::shade_memo::spots(st, &around);
        if around.is_empty() || units.len() < 2 && !whose.contains(&u32::MAX) {
            return Ok(json!({"objects": 0}));
        }
        let card = crate::shut::device(units.iter().flatten().filter_map(|i| st.objs.peek(i)).map(|o| o.mesh.nv()).sum(), RAYS);
        let how = format!("{RAYS}{}", card.as_deref().unwrap_or_default());
        let (mut todo, mut fresh) = (Vec::new(), Vec::new());
        for (k, id) in units.iter().enumerate().flat_map(|(k, l)| l.iter().map(move |i| (k as u32, i))) {
            let Some(ob) = st.objs.peek(id).filter(|o| o.inst.is_empty() && o.mesh.nv() > 0 && !sheer.contains(id)) else { continue };
            let boxes = spots.iter().filter(|b| whose[b.3 as usize] != k).copied();
            let Some(area) = crate::shade_memo::touch(st, id, &how, boxes) else { continue };
            match crate::shade_memo::had(area.key) {
                Some(d) => todo.push((id.clone(), d.1.iter().map(|x| x[0]).collect())),
                None => {
                    let mut w = ob.mesh.clone();
                    w.transform(ob.xf);
                    fresh.push((k, id, w, area));
                }
            }
        }
        let all = if fresh.is_empty() { None } else { crate::shade_memo::round(st, &around, |i| whose[i]) };
        let caches: Vec<_> = fresh.iter().map(|x| x.3.samples()).collect();
        let cast = all.as_ref().map(|all| crate::shut::Shut::new(all, RAYS, true, card.is_some()));
        let shut = |j: usize, l: &[usize]| -> Vec<f32> {
            let (k, _, w, area) = &fresh[j];
            let mut out = vec![0f32; l.len()];
            let Some(cast) = &cast else { return out };
            let some: Vec<usize> = (0..l.len()).filter(|i| area.possible(w.pos[l[*i]])).collect();
            let spots: Vec<(V3, V3)> = some.iter().map(|i| (w.pos[l[*i]], norm_or(w.nrm[l[*i]], Y))).collect();
            let got = caches[j].many(&spots, |l| {
                let probes = l.iter().map(|(p, nn)| engine_core_trace::reel::Probe { o: area.local.origin(*p, *nn), n: *nn, reach: area.local.reach, phase: 0.0, who: *k }).collect();
                cast.open(probes, false).into_iter().map(|open| sm(0.08, 0.95, 1.0 - open) * 0.8).collect()
            });
            some.iter().zip(got).for_each(|(i, v)| out[*i] = v);
            out
        };
        let made = crate::dim::dims(&fresh.iter().map(|x| (&x.2, x.3.local.reach)).collect::<Vec<_>>(), &shut);
        for cache in caches { cache.save(); }
        for ((_, id, _, area), dim) in fresh.iter().zip(made) {
            crate::shade_memo::keep(area.key, std::sync::Arc::new((Mesh::new(), dim.iter().map(|x| [*x, 0.0, 0.0]).collect())));
            todo.push(((*id).clone(), dim));
        }
        todo.retain(|x| x.1.iter().any(|d| *d >= 0.004));
        let done = todo.len();
        for (id, dim) in todo {
            let ob = st.obj_mut(&id)?;
            for (x, s) in ob.mesh.col.iter_mut().zip(&dim) {
                [0.72, 0.75, 0.78].iter().enumerate().for_each(|(i, c)| x[i] = (x[i] as f32 * (1.0 - s * c) + 0.5) as u8);
            }
        }
        Ok(json!({"objects": done}))
    })
    .arg("units", "string[][]", "哪几个物体算一个零件")
    .opt("among", "string[]", "全部", "只看这几个物体")
    .opt("skip", "string[]", "没有", "这几个不算:贴在面上的薄片")
    .ret("{objects: number}")
    .inner();

    reg.command("stage.gear", "记下门轴、滑轨和碰撞形状,存 GLB 时写成 KHR_physics_rigid_bodies", |ctx, a| {
        stage(ctx).gear = a.clone();
        Ok(json!({"joints": a["joints"].as_array().map_or(0, Vec::len)}))
    })
    .arg("joints", "Record<string, unknown>[]", "轴:{of, ids, with, at, axis, range, slide}")
    .arg("solids", "Record<string, unknown>[]", "碰撞:{id, shape}")
    .ret("{joints: number}")
    .inner();

    reg.command("stage.interact", "记下点击、开合和状态,存 GLB 时写进场景的 extras.livwerk.interact", |ctx, a| {
        let st = stage(ctx);
        if st.gear.is_null() {
            st.gear = json!({});
        }
        st.gear["interact"] = a.clone();
        Ok(json!({"controls": a["controls"].as_array().map_or(0, Vec::len)}))
    })
    .arg("version", "number", "格式版本")
    .arg("controls", "Record<string, unknown>[]", "点哪里、做什么")
    .arg("joints", "string[]", "能开合的关节名")
    .arg("states", "Record<string, unknown>[]", "命名状态")
    .ret("{controls: number}")
    .inner();

    reg.command("stage.note", "给物体记一段附加信息,存 GLB 时写进节点的 extras.livwerk", |ctx, a| {
        let id = args::s(a, "id", "").to_string();
        let st = stage(ctx);
        st.obj(&id)?;
        st.notes.insert(id.clone(), a["note"].clone());
        Ok(json!({"id": id}))
    })
    .arg("id", "string", "物体")
    .arg("note", "Record<string, unknown>", "附加信息")
    .ret("{id: string}")
    .inner();
}
