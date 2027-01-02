use crate::blend::Blend;
use crate::blend_assets::{id_at, image_path, packed};
use crate::blend_tree::{Chan, Leaf, Mask, Tree};
use crate::cmd_blend::id_name;
use crate::glb_in::Loaded;
use crate::stage::{Alpha, Mat, Tex};
use engine_api::ApiError;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
struct Counts {
    rough_metal: usize,
    blend_as_mask: usize,
    no_nodes: usize,
    alpha_ignored: usize,
    alpha_lost: usize,
    emit_approx: usize,
    one_sided: usize,
    two_bsdf: usize,
}

pub struct Mats<'p> {
    id: String,
    tex_max: u32,
    dir: Option<&'p Path>,
    sides: bool,
    names: HashMap<u64, String>,
    texs: HashMap<String, Option<String>>,
    used: HashMap<String, usize>,
    volume: Vec<String>,
    notes: Vec<String>,
    n: Counts,
}

fn lin(c: u8) -> f32 {
    crate::color::to_linear(c)
}

fn enc(x: f32) -> u8 {
    crate::color::to_byte(x)
}

impl<'p> Mats<'p> {
    pub fn new(id: &str, tex_max: u32, dir: Option<&'p Path>, sides: bool) -> Mats<'p> {
        Mats { id: id.to_string(), tex_max, dir, sides, names: HashMap::new(), texs: HashMap::new(), used: HashMap::new(), volume: Vec::new(), notes: Vec::new(), n: Counts::default() }
    }

    fn unique(&mut self, base: &str) -> String {
        let n = self.used.entry(base.to_string()).or_default();
        *n += 1;
        if *n == 1 { format!("{}.{base}", self.id) } else { format!("{}.{base}#{n}", self.id) }
    }

    fn external(&self, path: &str) -> Option<PathBuf> {
        let rel = path.strip_prefix("//")?.replace('\\', "/");
        if rel.split('/').any(|s| s == "..") || Path::new(&rel).is_absolute() || rel.contains(':') {
            return None;
        }
        Some(self.dir?.join(rel)).filter(|p| p.is_file())
    }

    fn load(&self, b: &Blend, addr: u64, srgb: bool) -> Result<Tex, String> {
        let im = b.view_as(addr, "Image").map_err(|e| e.msg)?.ok_or("Cannot find the data block of the image")?;
        let path = image_path(&im).map_err(|e| e.msg)?;
        let bytes = match packed(&im).map_err(|e| e.msg)? {
            Some(d) => d.to_vec(),
            None => std::fs::read(self.external(&path).ok_or_else(|| format!("not packed, and not found beside the file ({path})"))?).map_err(|e| e.to_string())?,
        };
        let img = crate::imgfile::decode(&bytes, Path::new(&path.replace('\\', "/")))?;
        Ok(crate::imgfile::shrink(Tex { w: img.w, h: img.h, px: img.px, srgb }, self.tex_max))
    }

    fn emit_tex(&mut self, key: String, name: &str, got: Result<Tex, String>, out: &mut Loaded) -> Option<String> {
        let r = match got {
            Ok(t) => {
                let n = self.unique(name);
                out.texs.push((n.clone(), t));
                Some(n)
            }
            Err(e) => {
                self.notes.push(format!("Cannot read image {name}: {e}"));
                None
            }
        };
        self.texs.insert(key, r.clone());
        r
    }

    fn tex(&mut self, b: &Blend, addr: u64, srgb: bool, out: &mut Loaded) -> Option<String> {
        let key = format!("{addr:x}/{srgb}");
        if let Some(t) = self.texs.get(&key) {
            return t.clone();
        }
        let name = id_at(b, addr).map_or_else(|| "image".to_string(), |x| x.1);
        let got = self.load(b, addr, srgb);
        self.emit_tex(key, &name, got, out)
    }

    fn compose(&mut self, b: &Blend, color: Option<u64>, mask: Mask, share: Option<Mask>, glow: bool, out: &mut Loaded) -> Option<String> {
        let (im, ch, inv) = mask;
        let key = format!("{:x}+{im:x}/{ch:?}/{inv}/{glow}/{share:?}", color.unwrap_or(0));
        if let Some(t) = self.texs.get(&key) {
            return t.clone();
        }
        let nm = |a: u64| id_at(b, a).map_or_else(|| "image".to_string(), |x| x.1);
        let name = format!("{}{}.{ch:?}{}{}{}", color.map(|c| nm(c) + "+").unwrap_or_default(), nm(im), if inv { "inv" } else { "" }, if glow { ".glow" } else { ".alpha" }, if share.is_some() { "+share" } else { "" });
        let pick = |t: &Tex, x: u32, y: u32, w: u32, h: u32, ch: Chan, inv: bool| -> u8 {
            let p = t.at((x as u64 * t.w as u64 / w as u64) as u32, (y as u64 * t.h as u64 / h as u64) as u32);
            let v = match ch {
                Chan::R => p[0],
                Chan::G => p[1],
                Chan::B => p[2],
                Chan::A => p[3],
                Chan::Luma => ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8,
            };
            if inv { 255 - v } else { v }
        };
        let got = (|| -> Result<Tex, String> {
            let m = self.load(b, im, false)?;
            let sh = share.map(|s| self.load(b, s.0, false).map(|t| (t, s.1, s.2))).transpose()?;
            let c = color.map(|c| self.load(b, c, true)).transpose()?;
            let (w, h) = c.as_ref().map_or((m.w, m.h), |c| (c.w, c.h));
            if w == 0 || h == 0 || m.w == 0 || m.h == 0 {
                return Err("The image is empty".into());
            }
            let mut t = Tex::new(w, h, true);
            for y in 0..h {
                for x in 0..w {
                    let mut v = pick(&m, x, y, w, h, ch, inv);
                    if let Some((st, sc, si)) = &sh {
                        let s = pick(st, x, y, w, h, *sc, *si) as f32 / 255.0;
                        v = (255.0 * (1.0 - s * (1.0 - v as f32 / 255.0)) + 0.5) as u8;
                    }
                    let k = c.as_ref().map_or([255, 255, 255, 255], |c| c.at(x, y));
                    t.put(x, y, if glow { let f = v as f32 / 255.0; [enc(lin(k[0]) * f), enc(lin(k[1]) * f), enc(lin(k[2]) * f), 255] } else { [k[0], k[1], k[2], v] });
                }
            }
            Ok(t)
        })();
        self.emit_tex(key, &name, got, out)
    }

    pub fn name(&mut self, b: &Blend, addr: u64, out: &mut Loaded) -> Result<String, ApiError> {
        if let Some(n) = self.names.get(&addr) {
            return Ok(n.clone());
        }
        let Some(ma) = b.view_as(addr, "Material")? else {
            return Ok(format!("{}.default", self.id));
        };
        let name = self.unique(&id_name(&ma)?);
        let mut mat = Mat { base: [ma.f32("r")?, ma.f32("g")?, ma.f32("b")?, 1.0], ..Mat::default() };
        let nodes_on = b.version >= 500 || !ma.has("use_nodes") || ma.int("use_nodes")? != 0;
        let nt = if ma.has("nodetree") && nodes_on { ma.deref("nodetree", "bNodeTree")? } else { None };
        let (mut a_mask, mut a_const, mut a_lost) = (None, 1.0f32, false);
        let (mut base_img, mut share, mut pattern) = (None, None, None);
        match nt {
            None => self.n.no_nodes += 1,
            Some(nt) => {
                let t = Tree::read(&nt)?;
                if t.volume_only() {
                    self.volume.push(name.clone());
                }
                let leaves = t.leaves();
                let prs: Vec<&Leaf> = leaves.iter().filter(|l| l.node.idname == "ShaderNodeBsdfPrincipled").collect();
                let textured = prs.iter().copied().find(|l| l.node.input("Base Color").and_then(|s| t.color_image(l.node, s, 6)).is_some());
                let main = textured.or(prs.first().copied()).or_else(|| leaves.iter().find(|l| l.node.idname == "ShaderNodeBsdfDiffuse"));
                self.n.two_bsdf += (prs.len() > 1) as usize;
                if let Some(l) = main {
                    let sh = l.node;
                    let pr = sh.idname == "ShaderNodeBsdfPrincipled";
                    if let Some(cs) = sh.any(&["Base Color", "Color"]) {
                        base_img = t.color_image(sh, cs, 6);
                        match base_img {
                            Some(_) => mat.base = [1.0, 1.0, 1.0, 1.0],
                            None => {
                                if let Some(c) = t.color_const(sh, cs, 6) {
                                    mat.base = [c[0], c[1], c[2], 1.0];
                                }
                            }
                        }
                    }
                    mat.normal_tex = sh.input("Normal").and_then(|s| t.any_image(sh, s, &["Color", "Normal"], 6)).and_then(|im| self.tex(b, im, false, out));
                    let (r, m) = (sh.input("Roughness").and_then(|s| t.float(sh, s)), sh.input("Metallic").and_then(|s| t.float(sh, s)));
                    self.n.rough_metal += (pr && (r.is_none() || m.is_none())) as usize;
                    let rough0 = mat.num("surf.rough");
                    mat.put("surf.rough", r.unwrap_or(rough0).clamp(0.03, 1.0));
                    mat.put("surf.metal", m.unwrap_or(0.0).clamp(0.0, 1.0));
                    share = l.blend;
                    pattern = sh.any(&["Base Color", "Color"]).and_then(|s| t.bright_pattern(sh, s));
                    a_mask = l.alpha;
                    a_const = l.alpha_w;
                    a_lost = l.unknown;
                    if let Some(s) = sh.input("Alpha") {
                        match t.float(sh, s) {
                            Some(v) => a_const *= v.clamp(0.0, 1.0),
                            None => match t.channel(sh, s, 4) {
                                Some((im, ch)) => a_mask = a_mask.or(Some((im, ch, false))),
                                None => a_lost = true,
                            },
                        }
                    }
                }
                self.glow(b, &t, &leaves, main, &mut mat, out);
            }
        }
        self.n.alpha_lost += (a_lost && a_mask.is_none()) as usize;
        let bm = if ma.has("blend_method") { ma.int("blend_method")? } else { 0 };
        let old = b.version < 402;
        let active = a_mask.is_some() || a_const < 0.999;
        if active && old && bm == 0 {
            self.n.alpha_ignored += 1;
        } else if let Some(mask) = a_mask {
            mat.base_tex = match base_img {
                Some(bi) if mask == (bi, Chan::A, false) && share.is_none() => self.tex(b, bi, true, out),
                _ => self.compose(b, base_img, mask, share, false, out),
            };
            if base_img.is_none() && pattern.is_some_and(|(pi, pc)| (pi, pc) == (mask.0, mask.1)) {
                mat.base = [1.0, 1.0, 1.0, 1.0];
            }
            mat.alpha = Alpha::Mask(if old && bm == 3 { ma.f32("alpha_threshold")?.clamp(0.01, 0.99) } else { 0.5 });
            mat.two_sided = true;
            let blended = if old { bm == 5 } else { ma.has("surface_render_method") && ma.int("surface_render_method")? == 1 };
            self.n.blend_as_mask += blended as usize;
        } else if active {
            mat.base[3] = a_const;
            mat.alpha = Alpha::Blend;
            mat.two_sided = true;
        }
        if mat.base_tex.is_none() {
            mat.base_tex = base_img.and_then(|bi| self.tex(b, bi, true, out));
        }
        let cull = ma.has("blend_flag") && ma.int("blend_flag")? & (1 << 2) != 0;
        if !mat.two_sided && !cull {
            if self.sides { mat.two_sided = true } else { self.n.one_sided += 1 }
        }
        out.mats.push((name.clone(), mat));
        self.names.insert(addr, name.clone());
        Ok(name)
    }

    fn glow<'t, 'a>(&mut self, b: &Blend, t: &'t Tree<'a>, leaves: &[Leaf<'t, 'a>], main: Option<&Leaf<'t, 'a>>, mat: &mut Mat, out: &mut Loaded) {
        let mut pick: Option<([f32; 3], Option<u64>, Option<Mask>)> = None;
        if let Some(l) = leaves.iter().filter(|l| l.node.idname == "ShaderNodeEmission").max_by(|a, b| a.weight.total_cmp(&b.weight)) {
            let n = l.node;
            let (cs, ss) = (n.input("Color"), n.input("Strength"));
            let img = cs.and_then(|s| t.color_image(n, s, 6));
            let c = if img.is_some() { [1.0; 4] } else { cs.and_then(|s| t.color_const(n, s, 6)).unwrap_or([1.0; 4]) };
            let strength = ss.and_then(|s| t.float(n, s));
            self.n.emit_approx += (strength.is_none() || l.unknown || (img.is_none() && cs.is_some_and(|s| t.src(n, s).is_some()))) as usize;
            let k = strength.unwrap_or(1.0).max(0.0) * l.weight;
            pick = Some(([c[0] * k, c[1] * k, c[2] * k], img, l.blend));
        } else if let Some(l) = main.filter(|l| l.node.idname == "ShaderNodeBsdfPrincipled") {
            let n = l.node;
            if let Some(cs) = n.any(&["Emission Color", "Emission"]) {
                let img = t.color_image(n, cs, 6);
                let c = if img.is_some() { [1.0; 4] } else { t.color_const(n, cs, 6).unwrap_or([0.0; 4]) };
                let k = n.input("Emission Strength").map_or(1.0, |s| t.float(n, s).unwrap_or(1.0)).max(0.0);
                pick = Some(([c[0] * k, c[1] * k, c[2] * k], img, None));
            }
        }
        let Some((e, img, mask)) = pick else { return };
        if e[0].max(e[1]).max(e[2]) <= 0.0 {
            return;
        }
        let _ = mat.set("surf.emit_rgb", &e);
        mat.emit_tex = match (img, mask) {
            (i, Some(m)) => self.compose(b, i, m, None, true, out),
            (Some(i), None) => self.tex(b, i, true, out),
            (None, None) => None,
        };
    }

    pub fn volume(&self, name: &str) -> bool {
        self.volume.iter().any(|v| v == name)
    }

    pub fn notes(self) -> Vec<String> {
        let (mut n, c) = (self.notes, self.n);
        for (k, what) in [
            (c.rough_metal, "have a texture on roughness or metal that was not read (default values used)"),
            (c.blend_as_mask, "blend with a texture on alpha (treated as a cutout at 0.5)"),
            (c.no_nodes, "do not use nodes (only the viewport color was read)"),
            (c.alpha_ignored, "have something on alpha but are set to opaque (EEVEE before 4.2 ignores alpha): kept opaque"),
            (c.alpha_lost, "have something on alpha or the mix factor that leads to no image (ignored)"),
            (c.emit_approx, "compute emission strength, color or share from nodes (approximated)"),
            (c.one_sided, "are opaque without backface culling in Blender (drawn on both sides); here they are single-sided (file.load with sides: true follows Blender)"),
            (c.two_bsdf, "mix two principled shaders by a texture (metal and paint, for example): roughness and metal come from the one with a base color texture"),
        ] {
            if k > 0 {
                n.push(format!("{k} materials: {what}"));
            }
        }
        n
    }
}
