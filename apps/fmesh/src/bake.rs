use crate::layers::Scene as Layers;
use crate::quant::{Off, STEPS, Src, build, off, parts};
use crate::texs::Pictures;
use crate::split::Part;
use engine_assets::fmesh::doc::{Doc, MatRow};
use engine_assets::fmesh::packed::Packed;
use engine_assets::fmesh::{self, wire};
use engine_assets::scenery::Scenery;
use engine_assets::{Model, crew, load_glb, scenery_from};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const FEW: usize = 4000;

pub struct Opt {
    pub pictures: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub own: bool,
    pub exact: bool,
    pub finer: Vec<String>,
    pub own_from: usize,
    pub rungs: Option<f32>,
}

pub struct Line {
    pub name: String,
    pub verts: usize,
    pub tris: usize,
    pub kinds: [usize; 3],
    pub chunks: usize,
    pub step: Option<f32>,
    pub off: Off,
}

fn refuse(m: &Model) -> Result<(), String> {
    let why = if m.parts.iter().any(|p| p.skin >= 0) { "has a skeleton" } else if m.parts.iter().any(|p| !p.morphs.is_empty()) { "has shape keys" } else if !m.clips.is_empty() { "has animation" } else if m.extras.splat.is_some() { "has splats" } else if m.extras.physics.is_some() { "has physics" } else { return Ok(()) };
    Err(format!("{why}: only still scene models can be baked"))
}

fn root(up: &mut [usize], mut i: usize) -> usize {
    while up[i] != i {
        up[i] = up[up[i]];
        i = up[i];
    }
    i
}

fn groups(list: &[Src], places: &[Option<[u32; 12]>], file: &[usize]) -> (Vec<usize>, Vec<bool>) {
    let mut up: Vec<usize> = (0..list.len()).collect();
    let mut mixed = vec![false; list.len()];
    let mut at: HashMap<([u32; 12], [u32; 3]), usize> = HashMap::new();
    let mut world: HashMap<[i64; 3], ([u32; 12], usize)> = HashMap::new();
    for (i, (s, place)) in list.iter().zip(places).enumerate() {
        let Some(place) = place else { continue };
        let xf = place.map(f32::from_bits);
        for p in &s.pos {
            let j = *at.entry((*place, p.map(|x| (x + 0.0).to_bits()))).or_insert(i);
            if j != i {
                let (a, b) = (root(&mut up, i), root(&mut up, j));
                up[a] = b;
            }
            let w: [i64; 3] = std::array::from_fn(|r| ((xf[r * 4] * p[0] + xf[r * 4 + 1] * p[1] + xf[r * 4 + 2] * p[2] + xf[r * 4 + 3]) as f64 * 4096.0).round() as i64);
            for k in if file[i] > 0 { 0..27 } else { 0..0 } {
                let by = world.get(&[w[0] + k % 3 - 1, w[1] + k / 3 % 3 - 1, w[2] + k / 9 - 1]).filter(|o| file[o.1] != file[i]);
                if let Some(o) = by {
                    (mixed[i], mixed[o.1]) = (true, true);
                }
            }
            let near = *world.entry(w).or_insert((*place, i));
            if near.0 != *place {
                (mixed[i], mixed[near.1]) = (true, true);
            }
        }
    }
    let of: Vec<usize> = (0..list.len()).map(|i| root(&mut up, i)).collect();
    (of, mixed)
}

fn steps(list: &[Src], of: &[usize], mixed: &[bool], exact: bool) -> Vec<Option<f32>> {
    let mut plan: HashMap<usize, (f32, f32, f32, bool)> = HashMap::new();
    for (i, s) in list.iter().enumerate() {
        let e = plan.entry(of[i]).or_insert((f32::MAX, 0.0, 0.0, false));
        *e = (e.0.min(s.slack()), e.1.max(s.span()), e.2.max(s.far()), e.3 || mixed[i]);
    }
    let choose = |(slack, span, far, mixed): (f32, f32, f32, bool)| -> Option<f32> {
        let fit = STEPS.iter().map(|e| 2f32.powi(*e)).filter(|s| far / s < 8_000_000.0).collect::<Vec<_>>();
        let ok: Vec<f32> = fit.iter().copied().filter(|s| s * 0.5 <= slack).collect();
        if exact || mixed { None } else { ok.iter().copied().find(|s| span / s <= 65_000.0).or(ok.last().copied()) }
    };
    of.iter().map(|g| choose(plan[g])).collect()
}

fn settle(scene: &Layers, of: &[usize], step: &mut [Option<f32>]) -> Vec<Option<Vec<Part>>> {
    let list = scene.list;
    let mut size: HashMap<usize, usize> = HashMap::new();
    of.iter().zip(list).for_each(|(g, s)| *size.entry(*g).or_default() += s.pos.len());
    for round in 0.. {
        let mut cut: Vec<_> = crew::ordered(list.len(), |i| parts(&list[i], step[i]));
        let wide: HashSet<usize> = (0..list.len()).filter(|i| cut[*i].is_none()).map(|i| of[i]).collect();
        for i in (0..list.len()).filter(|i| wide.contains(&of[*i])) {
            step[i] = None;
            cut[i] = parts(&list[i], None);
        }
        let bad: HashSet<usize> = scene.bad(step).iter().enumerate().filter(|x| *x.1).map(|x| of[x.0]).collect();
        if bad.is_empty() {
            return cut;
        }
        for i in (0..list.len()).filter(|i| bad.contains(&of[*i])) {
            step[i] = step[i].map(|s| s * 0.25).filter(|s| round < STEPS.len() && size[&of[i]] > FEW && *s >= 2f32.powi(STEPS[0]));
        }
        eprintln!("  薄层第 {} 轮:{} 组换细,共 {} 个顶点", round + 1, bad.len(), bad.iter().map(|g| size[g]).sum::<usize>());
    }
    unreachable!("每一轮都有一组变细")
}

fn meshes(scene: &Layers, file: &[usize], opt: &Opt) -> Vec<(Packed, Option<f32>, Off)> {
    let list = scene.list;
    let places: Vec<Option<[u32; 12]>> = scene.places.iter().map(|p| p.first().copied().filter(|_| p.len() == 1)).collect();
    let (of, mixed) = groups(list, &places, file);
    let mut step = steps(list, &of, &mixed, opt.exact);
    let cut = settle(scene, &of, &mut step);
    crew::ordered(list.len(), |i| {
        let m = build(&list[i], step[i], cut[i].as_deref().expect("不压总能切开"));
        let o = off(&list[i], step[i], &m);
        (m, step[i], o)
    })
}

fn forge_models(bytes: &[u8]) -> Option<String> {
    use serde_json::Value;
    use std::collections::BTreeSet;

    fn valid_hash(hash: &str) -> bool {
        (2..=14).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    }

    fn collect<'a>(note: &'a Value, pairs: &mut BTreeSet<(&'a str, &'a str)>,
        variants: &mut BTreeSet<(&'a str, &'a str, &'a str)>, truncated: &mut bool) {
        if let (Some(part), Some(hash)) = (note["part"].as_str(), note["hash"].as_str()) {
            let valid = !part.trim().is_empty() && part != "." && part != ".."
                && !part.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '"'))
                && valid_hash(hash);
            if valid {
                if part.len() > 96 {
                    *truncated = true;
                } else {
                    if pairs.insert((part, hash)) && pairs.len() > 32 {
                        pairs.pop_last();
                        *truncated = true;
                    }
                    if let Some(binding) = note["bindingHash"].as_str().filter(|s| valid_hash(s)) {
                        if variants.insert((part, hash, binding)) && variants.len() > 32 {
                            variants.pop_last();
                            *truncated = true;
                        }
                    }
                }
            }
        }
        if let Some(parts) = note["parts"].as_array() {
            for child in parts {
                collect(child, pairs, variants, truncated);
            }
        }
    }

    let len = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?) as usize;
    let chunk = bytes.get(20..)?.get(..len)?;
    let json: Value = serde_json::from_slice(chunk).ok()?;
    let mut pairs = BTreeSet::new();
    let mut variants = BTreeSet::new();
    let mut truncated = false;
    for node in json["nodes"].as_array()? {
        if let Some(note) = node["extras"].get("forge") {
            collect(note, &mut pairs, &mut variants, &mut truncated);
        }
    }
    if pairs.is_empty() && !truncated { return None; }
    variants.retain(|&(part, hash, _)| pairs.contains(&(part, hash)));
    loop {
        let mut summary = serde_json::json!({"pairs": pairs, "truncated": truncated});
        if variants.is_empty() { return Some(summary.to_string()); }
        summary["variants"] = serde_json::json!(variants);
        let text = summary.to_string();
        if text.len() < 4096 { return Some(text); }
        truncated = true;
        variants.pop_last();
    }
}

struct Open {
    doc: Doc,
    names: Vec<(String, u32)>,
    list: Vec<Src>,
    places: Vec<Vec<[u32; 12]>>,
    double: Vec<bool>,
}

fn open(glb: &Path, out: &Path, opt: &Opt) -> Result<Open, String> {
    let bytes = std::fs::read(glb).map_err(|e| format!("{}:{e}", glb.display()))?;
    if let Some(d) = &opt.pictures {
        crate::glb::lend(d);
    }
    let mut raw = load_glb(&bytes)?.spread(false);
    refuse(&raw)?;
    let models = forge_models(&bytes);
    if opt.rungs.is_some() {
        let (wide, made) = crate::cells::cut(&mut raw);
        println!("  跨度大的 {wide} 段按 5 米分成 {made} 段");
    }
    let (base, _) = scenery_from::base_leveled(&raw, !opt.own, opt.own, None, scenery_from::CAP_ERR, opt.cache.as_deref(), || 0.0)?;
    let s: &Scenery = base.scenery.as_ref().ok_or("No scene")?;
    let mut pics = Pictures::new(&bytes, &raw, opt.pictures.as_deref(), &out.join("tex"))?;
    let mut doc = Doc { notes: base.notes.clone(), placed: s.placed.clone(), ..Default::default() };
    for (k, m) in base.materials.iter().enumerate() {
        let mut material = m.clone();
        material.base_image = match raw.materials.get(k).map(|r| r.base_image) {
            Some(i) if i >= 0 => pics.take(i as usize)? as i32,
            _ => -1,
        };
        let maps = raw.maps.get(k).into_iter().flatten().map(|(name, i)| Ok((name.clone(), pics.take(*i)?))).collect::<Result<_, String>>()?;
        doc.mats.push(MatRow { material, maps, params: base.mat_params.get(k).cloned().unwrap_or_default() });
    }
    let sizes: Vec<f32> = doc.mats.iter().map(|m| m.maps.iter().map(|x| x.1 as i32).chain([m.material.base_image]).filter_map(|i| usize::try_from(i).ok()).map(|i| pics.list[i].size[0].max(pics.list[i].size[1])).max().unwrap_or(2048) as f32).collect();
    let owned: Vec<bool> = raw.parts.iter().enumerate().filter(|(_, p)| !p.indices.is_empty()).map(|(i, _)| raw.lods.get(i).is_some_and(|l| !l.is_empty())).collect();
    let mut places: Vec<Vec<[u32; 12]>> = vec![Vec::new(); s.protos.len()];
    let mut scale = vec![0f32; s.protos.len()];
    for p in &s.placed {
        places[p.proto as usize].push(std::array::from_fn(|i| p.xf[i / 4][i % 4].to_bits()));
        let x = &p.xf;
        scale[p.proto as usize] = scale[p.proto as usize].max((0..3).map(|c| (x[0][c] * x[0][c] + x[1][c] * x[1][c] + x[2][c] * x[2][c]).sqrt()).fold(0.0, f32::max));
    }
    let list: Vec<Src> = s.protos.iter().enumerate().map(|(i, p)| {
        let x = &p.pieces[0];
        let m = &base.materials[x.material as usize];
        Src::new(&x.mesh, sizes[x.material as usize], m.alpha_mode == "BLEND", !owned.get(i).copied().unwrap_or(false), scale[i])
    }).collect();
    let mut list = list;
    if opt.finer.iter().any(|n| glb.file_stem().is_some_and(|f| f.to_string_lossy() == **n)) {
        finer(&mut list, s, &base.materials, opt.own_from);
    }
    if let Some(loose) = opt.rungs {
        rungs(&mut list, s, &base, loose, opt.cache.as_deref());
    }
    let double: Vec<bool> = s.protos.iter().map(|p| base.materials[p.pieces[0].material as usize].double_sided).collect();
    let names = s.protos.iter().map(|p| (p.name.clone(), p.pieces[0].material)).collect();
    let rest = engine_assets::Pose::rest(&raw).world;
    doc.lights = raw.extras.lights.iter().map(|l| engine_assets::extras::AssetLight { local: rest.get(l.node).copied().unwrap_or_default() * l.local, node: usize::MAX, ..l.clone() }).collect();
    doc.texs = pics.list;
    let kv = |k: &str, v: String| (k.to_string(), v);
    doc.source = vec![
        kv("file", glb.file_name().unwrap_or_default().to_string_lossy().into_owned()),
        kv("fnv", engine_api::Fnv::of(&bytes)),
        kv("hash", wire::hex(wire::digest(&bytes))),
        kv("mark", fmesh::mark(glb).map_err(|e| e.to_string())?),
        kv("tool", format!("engine-fmesh {}", env!("CARGO_PKG_VERSION"))),
        kv("options", format!("lod={} exact={}", if opt.own { "own" } else { "auto" }, opt.exact)),
    ];
    if let Some(value) = models {
        doc.source.push(kv("forge.models", value));
    }
    Ok(Open { doc, names, list, places, double })
}

fn shine(params: &[Vec<(String, Vec<f32>)>], at: usize) -> f32 {
    let of = |name: &str, or: f32| params.get(at).and_then(|l| l.iter().find(|p| p.0 == name)).and_then(|p| p.1.first()).copied().unwrap_or(or).clamp(0.0, 1.0);
    let coat = of("surf.coat", 0.0) * 0.4;
    ((1.0 - of("surf.rough", 0.7)).powf(1.5) * (0.25 + 0.75 * of("surf.metal", 0.0))).max(coat).clamp(0.02, 0.8)
}

fn rungs(list: &mut [Src], s: &Scenery, base: &Model, loose: f32, cache: Option<&Path>) {
    let mats = &base.materials;
    let was: [usize; 2] = [list.iter().map(|x| x.levels.iter().map(Vec::len).sum::<usize>()).sum(), list.iter().map(|x| x.levels.len()).sum()];
    let lit = |i: usize| base.mat_params.get(s.protos[i].pieces[0].material as usize).is_some_and(|l| l.iter().any(|p| p.0.starts_with("surf.emit")));
    let family = |i: usize| s.protos[i].name.rsplit_once('#').map_or(s.protos[i].name.as_str(), |x| x.0).to_string();
    let glowing: HashSet<String> = (0..list.len()).filter(|i| lit(*i)).map(family).collect();
    let still: Vec<bool> = (0..list.len()).map(|i| lit(i) || list[i].levels[0].len() < 20_000 && glowing.contains(&family(i))).collect();
    let mut todo: Vec<(usize, &mut Src)> = list.iter_mut().enumerate().filter(|x| !still[x.0]).collect();
    todo.sort_by_key(|x| x.1.levels[0].len());
    let (todo, hits) = (std::sync::Mutex::new(todo), std::sync::atomic::AtomicUsize::new(0));
    let crowd = std::thread::available_parallelism().map_or(1, |n| n.get()).min(72);
    std::thread::scope(|scope| {
        for _ in 0..crowd {
            scope.spawn(|| crew::solo(|| while let Some((i, src)) = { let next = todo.lock().unwrap().pop(); next } {
                let at = s.protos[i].pieces[0].material as usize;
                let m = &mats[at];
                if m.alpha_mode == "BLEND" || m.alpha_mode == "MASK" {
                    continue;
                }
                let tex = s.textures.get(at).cloned().flatten().map(|t| t.pixels());
                let own = !src.made && src.levels.len() > 1 && crate::ladder::apart(src);
                let skin = crate::sight::Skin { tex: tex.as_ref().map_or(&[], |t| &t[..]), tint: [0, 1, 2].map(|k| m.base_color[k]), gloss: shine(&base.mat_params, at) };
                hits.fetch_add(crate::ladder::cached(src, &skin, own, loose, cache) as usize, std::sync::atomic::Ordering::Relaxed);
            }));
        }
    });
    println!("  发光的件和挨着它的小件不动:{} 件", still.iter().filter(|x| **x).count());
    println!("  分档 {} 件,旧结果直接用 {} 件;各档面数合计 {} → {},档数 {} → {}", list.len(), hits.into_inner(), was[0], list.iter().map(|x| x.levels.iter().map(Vec::len).sum::<usize>()).sum::<usize>(), was[1], list.iter().map(|x| x.levels.len()).sum::<usize>());
}

fn finer(list: &mut Vec<Src>, s: &Scenery, mats: &[engine_assets::model::Material], own_from: usize) {
    let held: Vec<std::sync::Mutex<Option<Src>>> = list.drain(..).map(|x| std::sync::Mutex::new(Some(x))).collect();
    let mut order: Vec<usize> = (0..held.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(held[*i].lock().unwrap().as_ref().map_or(0, |x| x.levels[0].len())));
    let done = crew::ordered(held.len(), |k| {
        let i = order[k];
        let mut src = held[i].lock().unwrap().take().expect("每件只取一次");
        let at = s.protos[i].pieces[0].material as usize;
        let (m, tex) = (&mats[at], s.textures.get(at).cloned().flatten().map(|t| t.pixels()));
        let clear = m.alpha_mode == "BLEND" || m.alpha_mode == "MASK";
        let told = if clear || src.levels.len() < 2 { Vec::new() } else { crate::finer::improve(&mut src, &crate::sight::Skin { tex: tex.as_ref().map_or(&[], |t| &t[..]), tint: [0, 1, 2].map(|k| m.base_color[k]), gloss: 0.0 }, own_from) };
        (i, src, told)
    });
    let mut out: Vec<Option<Src>> = (0..held.len()).map(|_| None).collect();
    let (mut was, mut now) = (0.0f64, 0.0f64);
    for (i, src, told) in done {
        for t in &told {
            let w = src.levels[0].len() as f64;
            (was, now) = (was + t.gap[0] as f64 * w, now + t.gap[1] as f64 * w);
            println!("  FINER {} 第 {} 级 面 {} → {} 差 {:.2} → {:.2}{}", s.protos[i].name, t.level, t.tris[0], t.tris[1], t.gap[0], t.gap[1], if t.own > 0 { format!(" 自带顶点 {}", t.own) } else { String::new() });
        }
        out[i] = Some(src);
    }
    list.extend(out.into_iter().flatten());
    println!("  FINER 合计 {:.3}", now / was.max(1e-9));
}

pub fn probe(glb: &Path, out: &Path, opt: &Opt, want: &str) -> Result<(), String> {
    let bytes = std::fs::read(glb).map_err(|e| e.to_string())?;
    if let Some(d) = &opt.pictures {
        crate::glb::lend(d);
    }
    let raw = load_glb(&bytes)?.spread(false);
    let (base, _) = scenery_from::base_leveled(&raw, !opt.own, opt.own, None, scenery_from::CAP_ERR, opt.cache.as_deref(), || 0.0)?;
    let s: &Scenery = base.scenery.as_ref().ok_or("No scene")?;
    let o = open(glb, out, opt)?;
    for (i, src) in o.list.iter().enumerate().filter(|x| want.is_empty() || want.split(',').any(|w| s.protos[x.0].name.starts_with(w))) {
        let at = s.protos[i].pieces[0].material as usize;
        let (m, tex) = (&base.materials[at], s.textures.get(at).cloned().flatten().map(|t| t.pixels()));
        println!("{} {} {}", s.protos[i].name, m.name, m.alpha_mode);
        crate::ladder::probe(src, &crate::sight::Skin { tex: tex.as_ref().map_or(&[], |t| &t[..]), tint: [0, 1, 2].map(|k| m.base_color[k]), gloss: shine(&base.mat_params, at) }, !src.made);
    }
    Ok(())
}

pub fn bake(set: &[&Path], out: &Path, opt: &Opt) -> Result<Vec<(Doc, Vec<Line>)>, String> {
    let (mut list, mut places, mut double, mut file, mut docs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, glb) in set.iter().enumerate() {
        let o = open(glb, out, opt)?;
        file.resize(file.len() + o.list.len(), k);
        list.extend(o.list);
        places.extend(o.places);
        double.extend(o.double);
        docs.push((o.doc, o.names));
    }
    let mut made = list.iter().zip(meshes(&Layers { list: &list, places: &places, double: &double }, &file, opt));
    Ok(docs.into_iter().map(|(mut doc, names)| {
        let mut lines = Vec::new();
        for ((name, material), (src, (m, step, off))) in names.into_iter().zip(made.by_ref()) {
            let mut kinds = [0; 3];
            m.chunks.iter().for_each(|c| kinds[c.kind as usize] += c.n);
            lines.push(Line { name: name.clone(), verts: src.pos.len(), tris: src.levels[0].len(), kinds, chunks: m.chunks.len(), step, off });
            doc.protos.push((name, vec![[doc.meshes.len() as u32, material]]));
            doc.meshes.push(m);
        }
        (doc, lines)
    }).collect())
}
