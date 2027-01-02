use crate::fbx::Scene;
use crate::glb_in::Loaded;
use crate::stage::{Alpha, Mat, Tex};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Default)]
pub struct TexIn {
    pub spec_mr: bool,
    pub normal_dx: bool,
    pub tex_max: u32,
    pub weld: bool,
}

pub struct Opts<'a> {
    pub dir: Option<&'a Path>,
    pub t: TexIn,
}

const SLOTS: [&str; 4] = ["base", "normal", "emit", "mr"];

#[derive(Default)]
pub(crate) struct Cache {
    seen: BTreeMap<(PathBuf, u8), Option<String>>,
    spec_noted: bool,
}

fn find(dir: &Path, rel: &str, abs: &str) -> Option<PathBuf> {
    let (rel, abs) = (rel.replace('\\', "/"), abs.replace('\\', "/"));
    let base = [&rel, &abs].iter().find(|s| !s.is_empty()).and_then(|s| s.rsplit('/').next()).unwrap_or("").to_string();
    let mut tries: Vec<PathBuf> = Vec::new();
    if !rel.is_empty() && !rel.split('/').any(|s| s == "..") && !Path::new(&rel).is_absolute() {
        tries.push(dir.join(&rel));
    }
    if !base.is_empty() {
        tries.extend([dir.join(&base), dir.join("Textures").join(&base), dir.join("textures").join(&base)]);
    }
    tries.into_iter().find(|p| p.is_file())
}

fn make(im: crate::imgfile::Img, slot: u8, t: &TexIn) -> Tex {
    let mut px = im.px;
    if slot == 1 && (t.normal_dx || im.two_channel) {
        crate::imgfile::fix_normal(&mut px, t.normal_dx, im.two_channel);
    }
    crate::imgfile::shrink(Tex { w: im.w, h: im.h, px, srgb: slot == 0 || slot == 2 }, t.tex_max)
}

pub(crate) fn attach(sc: &Scene, mi: i64, name: &str, id: &str, mat: &mut Mat, o: &Opts, c: &mut Cache, out: &mut Loaded) {
    let links: Vec<(i64, &str)> = sc.links.iter().filter(|l| l.1 == mi && sc.objs.get(&l.0).is_some_and(|x| x.0.name == "Texture")).map(|l| (l.0, l.2.as_str())).collect();
    for (tex, prop) in links {
        let slot: u8 = match prop {
            "DiffuseColor" => 0,
            "NormalMap" => 1,
            "EmissiveColor" => 2,
            "SpecularColor" if o.t.spec_mr => 3,
            "SpecularColor" => {
                if !c.spec_noted {
                    c.spec_noted = true;
                    out.notes.push("A texture is connected to SpecularColor. In FBX that is the specular color, so it was ignored. For metal/rough assets (G roughness, B metal) pass spec: \"mr\"".into());
                }
                continue;
            }
            _ => continue,
        };
        let tn = sc.objs[&tex].0;
        let (rel, abs) = (tn.val("RelativeFilename").map(|p| p.str()).unwrap_or(""), tn.val("FileName").map(|p| p.str()).unwrap_or(""));
        let content = sc.kids_of(tex, "Video").into_iter().next().and_then(|v| match sc.objs[&v].0.val("Content") {
            Some(crate::fbx_node::Prop::B(b)) if !b.is_empty() => Some(b),
            _ => None,
        });
        let (got, outside) = if let Some(b) = content {
            match crate::imgfile::decode(b, Path::new(rel)) {
                Ok(im) => {
                    let n = format!("{name}.{}", SLOTS[slot as usize]);
                    out.texs.push((n.clone(), make(im, slot, &o.t)));
                    (Some(n), false)
                }
                Err(e) => {
                    out.notes.push(format!("Cannot read the packed texture of material {name}: {e}"));
                    (None, false)
                }
            }
        } else {
            let Some(file) = o.dir.and_then(|d| find(d, rel, abs)) else {
                out.notes.push(format!("The texture file of material {name} is missing (neither in the FBX nor beside it): {}", if rel.is_empty() { abs } else { rel }));
                continue;
            };
            let key = (file, slot);
            if !c.seen.contains_key(&key) {
                let got = match std::fs::read(&key.0).map_err(|e| e.to_string()).and_then(|b| crate::imgfile::decode(&b, &key.0)) {
                    Ok(im) => {
                        let stem = key.0.file_stem().and_then(|s| s.to_str()).unwrap_or("tex");
                        let n = format!("{id}.{stem}");
                        let n = if out.texs.iter().any(|t| t.0 == n) { format!("{n}.{}", c.seen.len()) } else { n };
                        out.texs.push((n.clone(), make(im, slot, &o.t)));
                        Some(n)
                    }
                    Err(e) => {
                        out.notes.push(format!("Cannot read texture {}: {e}", key.0.display()));
                        None
                    }
                };
                c.seen.insert(key.clone(), got);
            }
            (c.seen[&key].clone(), true)
        };
        let Some(n) = got else { continue };
        match slot {
            0 => {
                let cut = outside && out.texs.iter().find(|t| t.0 == n).is_some_and(|t| t.1.px.chunks_exact(4).filter(|p| p[3] < 128).count() * 500 > t.1.px.len() / 4);
                if cut {
                    mat.alpha = Alpha::Mask(0.5);
                    mat.two_sided = true;
                }
                mat.base_tex = Some(n);
                mat.base = [1.0, 1.0, 1.0, 1.0];
            }
            1 => mat.normal_tex = Some(n),
            2 => {
                mat.emit_tex = Some(n);
                if mat.rgb("surf.emit_rgb") == [0.0; 3] {
                    let _ = mat.set("surf.emit_rgb", &[1.0; 3]);
                }
            }
            _ => {
                if let Some(t) = out.texs.iter().find(|t| t.0 == n).map(|t| t.1.clone()) {
                    let pack = engine_assets::datamap::DataPacker::new(1.0, 1.0, 0.0);
                    let mut d = crate::stage::Tex::new(t.w, t.h, false);
                    for y in 0..t.h {
                        for x in 0..t.w {
                            d.put(x, y, pack.texel(Some(t.at(x, y)), None, None));
                        }
                    }
                    let dn = format!("{n}.data");
                    out.texs.push((dn.clone(), d));
                    mat.data_tex = Some(dn);
                    mat.put("surf.rough_map", 1.0);
                    mat.put("surf.metal", 1.0);
                }
            }
        }
    }
}
