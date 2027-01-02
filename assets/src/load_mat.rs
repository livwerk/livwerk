use crate::datamix;
use crate::glb::Glb;
use crate::img::{self, Rgba};
use crate::load_tex::{self as lt, Tri, Xf};
use crate::model::{Image, Material, MeshPart};
use serde_json::Value;
use std::collections::HashMap;
use std::rc::Rc;

#[path = "load_mat_ext.rs"]
mod ext;

pub use ext::ext_params;

pub struct Converted {
    pub materials: Vec<Material>,
    pub maps: Vec<Vec<(String, usize)>>,
    pub params: Vec<Vec<(String, Vec<f32>)>>,
    pub notes: Vec<String>,
    pub others: Vec<Vec<[f32; 2]>>,
}

fn f32s<const N: usize>(v: &Value, default: [f32; N]) -> [f32; N] {
    let mut out = default;
    for (i, x) in v.as_array().map(|a| a.as_slice()).unwrap_or(&[]).iter().take(N).enumerate() {
        out[i] = x.as_f64().unwrap_or(default[i] as f64) as f32;
    }
    out
}

fn num(v: &Value, default: f32) -> f32 {
    v.as_f64().map_or(default, |x| x as f32)
}

fn decodable(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG") || bytes.starts_with(&[0xFF, 0xD8]) || bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") || crate::ktx2::check(bytes).is_ok()
}

pub(crate) fn png_fast(w: u32, h: u32, data: &[u8]) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::NoFilter).write_image(data, w, h, image::ExtendedColorType::Rgba8).map_err(|e| format!("Cannot encode PNG: {e}"))?;
    Ok(out)
}

#[derive(Clone, Copy, PartialEq)]
struct Tex {
    image: usize,
    set: u32,
    xf: Xf,
}

fn bits(t: &Option<Tex>) -> Vec<u32> {
    t.map_or(vec![u32::MAX], |t| [t.image as u32, t.set].into_iter().chain(t.xf.iter().map(|x| x.to_bits())).collect())
}

struct Ctx<'a> {
    textures: &'a [Value],
    images: &'a mut Vec<Image>,
    parts: &'a [MeshPart],
    uv1: &'a [Vec<[f32; 2]>],
    decoded: HashMap<usize, Option<Rc<Rgba>>>,
    made: HashMap<Vec<u32>, usize>,
    notes: Vec<String>,
    name: String,
    mat: usize,
}

impl Ctx<'_> {
    fn note(&mut self, what: String) {
        self.notes.push(format!("Material {}: {what}", self.name));
    }

    fn has_uv1(&self) -> bool {
        self.parts.iter().enumerate().any(|(i, p)| p.material == self.mat as i32 && self.uv1.get(i).is_some_and(|u| !u.is_empty()))
    }

    fn tex(&mut self, info: &Value, what: &str) -> Option<Tex> {
        let tex = info["index"].as_u64()? as usize;
        let tt = &info["extensions"]["KHR_texture_transform"];
        let mut set = tt["texCoord"].as_u64().or(info["texCoord"].as_u64()).unwrap_or(0) as u32;
        if set >= 2 {
            self.note(format!("{what} uses UV set {}. Only the first two are supported: set 1 is used", set + 1));
            set = 0;
        } else if set == 1 && !self.has_uv1() {
            self.note(format!("{what} uses UV set 2, but the mesh has no TEXCOORD_1: set 1 is used"));
            set = 0;
        }
        let xf = if tt.is_object() { lt::khr(f32s(&tt["offset"], [0.0; 2]), num(&tt["rotation"], 0.0), f32s(&tt["scale"], [1.0; 2])) } else { lt::IDENTITY };
        let t = self.textures.get(tex);
        let ok = |s: Option<u64>, images: &Vec<Image>| s.map(|s| s as usize).filter(|s| *s < images.len() && decodable(&images[*s].bytes));
        let image = ok(t.and_then(|t| t["source"].as_u64()), self.images).or_else(|| ok(t.and_then(|t| t["extensions"]["KHR_texture_basisu"]["source"].as_u64()), self.images));
        let Some(image) = image else {
            self.note(format!("{what} points to texture {tex}, which has no usable image (PNG / JPG / WebP / readable KTX2). Ignored"));
            return None;
        };
        Some(Tex { image, set, xf })
    }

    fn decode(&mut self, i: usize) -> Option<Rc<Rgba>> {
        if !self.decoded.contains_key(&i) {
            let d = img::decode(&self.images[i].bytes).map_err(|e| self.notes.push(format!("Material {}: cannot read image {} ({e})", self.name, self.images[i].name))).ok().map(Rc::new);
            self.decoded.insert(i, d);
        }
        self.decoded[&i].clone()
    }

    fn tris(&self, space: (u32, Xf), t: Tex) -> Vec<Tri> {
        let mut out = Vec::new();
        for (pi, p) in self.parts.iter().enumerate().filter(|(_, p)| p.material == self.mat as i32) {
            let set = |s: u32| if s == 1 { self.uv1.get(pi).map_or(&p.uvs[..], |u| &u[..]) } else { &p.uvs[..] };
            let (a, b) = (set(space.0), set(t.set));
            if a.len() != p.uvs.len() || b.len() != p.uvs.len() {
                continue;
            }
            for k in p.indices.chunks_exact(3) {
                let c = |uv: &[[f32; 2]], xf: &Xf| [0, 1, 2].map(|j| lt::apply(xf, uv[k[j] as usize]));
                out.push(Tri { dst: c(a, &space.1), src: c(b, &t.xf) });
            }
        }
        out
    }

    fn pixels(&mut self, t: Tex, space: (u32, Xf), size: Option<(u32, u32)>) -> Option<Rc<Rgba>> {
        let im = self.decode(t.image)?;
        let (w, h) = size.unwrap_or((im.width, im.height));
        if t.set == space.0 && t.xf == space.1 && (w, h) == (im.width, im.height) {
            return Some(im);
        }
        if t.set == space.0 {
            let Some(inv) = lt::inverse(&space.1) else {
                self.note("底色贴图的 UV 变换缩放是 0:别的贴图没法换到它的空间里,原样铺".into());
                return Some(im);
            };
            return Some(Rc::new(lt::resample(&im, &lt::then(&inv, &t.xf), w, h)));
        }
        let tris = self.tris(space, t);
        Some(Rc::new(lt::rebake(&im, &tris, w, h, 8)))
    }

    fn image_in(&mut self, t: Tex, space: (u32, Xf), what: &str) -> Option<usize> {
        if t.set == space.0 && t.xf == space.1 {
            return Some(t.image);
        }
        let px = self.pixels(t, space, None)?;
        let bytes = png_fast(px.width, px.height, &px.data).map_err(|e| self.note(e)).ok()?;
        self.images.push(Image { name: format!("{}.{what}", self.name), mime: "image/png".into(), bytes: crate::shared::intern(bytes) });
        Some(self.images.len() - 1)
    }

    fn orm(&self, mr: Option<Tex>, ao: Option<(Tex, f32)>, coat: Option<Tex>, rough: f32, space: (u32, Xf)) -> Option<usize> {
        let t = mr.filter(|t| coat.is_none() && rough == 1.0 && (t.set, t.xf) == space && ao.is_none_or(|a| a.0 == *t))?;
        crate::ktx2::is_ktx2(&self.images[t.image].bytes).then_some(t.image)
    }

    fn mix(&self, from: [Option<Tex>; 3], rough: f32, metal: f32, strength: f32, space: (u32, Xf)) -> Option<Vec<u8>> {
        let inv = lt::inverse(&space.1)?;
        let mut size = (0, 0);
        let mut slots = [None, None, None];
        for (slot, t) in slots.iter_mut().zip(from) {
            let Some(t) = t else { continue };
            let bytes = &self.images[t.image].bytes[..];
            let (w, h) = img::size(bytes).ok().filter(|_| t.set == space.0)?;
            size = (size.0.max(w), size.1.max(h));
            *slot = Some(datamix::Slot { bytes, same: t.xf == space.1, warp: lt::then(&inv, &t.xf) });
        }
        (size.0 > 0).then(|| datamix::pack(size, rough, metal, strength, &slots))
    }

    fn data_map(&mut self, mr: Option<Tex>, ao: Option<(Tex, f32)>, coat: Option<Tex>, rough: f32, metal: f32, space: (u32, Xf)) -> Option<usize> {
        let mut key = bits(&mr);
        key.extend(bits(&ao.map(|a| a.0)));
        key.extend(bits(&coat));
        key.extend([ao.map_or(0, |a| a.1.to_bits()), rough.to_bits(), metal.to_bits(), space.0]);
        key.extend(space.1.iter().map(|x| x.to_bits()));
        let geometric = mr.is_some_and(|t| t.set != space.0) || ao.is_some_and(|a| a.0.set != space.0) || coat.is_some_and(|t| t.set != space.0);
        if !geometric && let Some(i) = self.made.get(&key) {
            return Some(*i);
        }
        if let Some(bytes) = self.mix([mr, ao.map(|a| a.0), coat], rough, metal, ao.map_or(0.0, |a| a.1), space) {
            self.images.push(Image { name: format!("{}.data", self.name), mime: "image/x-livwerk-data".into(), bytes: crate::shared::intern(bytes) });
            self.made.insert(key, self.images.len() - 1);
            return Some(self.images.len() - 1);
        }
        let dims = |s: &mut Self, t: Option<Tex>| t.and_then(|t| s.decode(t.image)).map(|i| (i.width, i.height));
        let (d0, d1, d2) = (dims(self, mr), dims(self, ao.map(|a| a.0)), dims(self, coat));
        let (w, h) = [d0, d1, d2].into_iter().flatten().reduce(|a, b| (a.0.max(b.0), a.1.max(b.1))).unwrap_or((1, 1));
        let m = mr.and_then(|t| self.pixels(t, space, Some((w, h))));
        if mr.is_some() && m.is_none() {
            self.note("粗糙金属贴图解不开:粗糙、金属按系数".into());
        }
        let o = ao.and_then(|(t, _)| self.pixels(t, space, Some((w, h))));
        let cm = coat.and_then(|t| self.pixels(t, space, Some((w, h))));
        if coat.is_some() && cm.is_none() {
            self.note("清漆贴图解不开:清漆按系数".into());
        }
        let pack = crate::datamap::DataPacker::new(rough, metal, ao.map_or(0.0, |a| a.1));
        let mut data = vec![0u8; (w * h * 4) as usize];
        for (i, d) in data.chunks_exact_mut(4).enumerate() {
            let mr = m.as_ref().map(|m| [m.data[i * 4], m.data[i * 4 + 1], m.data[i * 4 + 2], m.data[i * 4 + 3]]);
            d.copy_from_slice(&pack.texel(mr, o.as_ref().map(|o| o.data[i * 4]), cm.as_ref().map(|c| c.data[i * 4])));
        }
        let bytes = png_fast(w, h, &data).map_err(|e| self.note(e)).ok()?;
        self.images.push(Image { name: format!("{}.data", self.name), mime: "image/png".into(), bytes: crate::shared::intern(bytes) });
        if !geometric {
            self.made.insert(key, self.images.len() - 1);
        }
        Some(self.images.len() - 1)
    }

    fn alpha_map(&mut self, base: Option<Tex>, t: Tex, factor: f32, space: (u32, Xf)) -> Option<usize> {
        let b = base.and_then(|b| self.pixels(b, space, None));
        let (w, h) = match &b {
            Some(b) => (b.width, b.height),
            None => self.decode(t.image).map(|i| (i.width, i.height))?,
        };
        let tr = self.pixels(t, space, Some((w, h)))?;
        let mut data = b.map_or_else(|| vec![255u8; (w * h * 4) as usize], |b| b.data.clone());
        let lut: [f32; 256] = std::array::from_fn(|v| (1.0 - factor * v as f32 / 255.0).max(0.02));
        for (i, d) in data.chunks_exact_mut(4).enumerate() {
            d[3] = (d[3] as f32 * lut[tr.data[i * 4] as usize] + 0.5) as u8;
        }
        let bytes = png_fast(w, h, &data).map_err(|e| self.note(e)).ok()?;
        self.images.push(Image { name: format!("{}.base", self.name), mime: "image/png".into(), bytes: crate::shared::intern(bytes) });
        Some(self.images.len() - 1)
    }
}

pub fn convert(g: &Glb, images: &mut Vec<Image>, parts: &mut [MeshPart], uv1: &[Vec<[f32; 2]>]) -> Converted {
    let mut out = Converted { materials: Vec::new(), maps: Vec::new(), params: Vec::new(), notes: Vec::new(), others: Vec::new() };
    let mut spaces = Vec::new();
    {
        let mut cx = Ctx { textures: g.arr("textures"), images, parts, uv1, decoded: HashMap::new(), made: HashMap::new(), notes: Vec::new(), name: String::new(), mat: 0 };
        for (i, m) in g.arr("materials").iter().enumerate() {
            cx.name = m["name"].as_str().map_or_else(|| format!("material{i}"), str::to_string);
            cx.mat = i;
            let r = ext::one(&mut cx, m);
            spaces.push(r.space);
            out.materials.push(r.material);
            out.maps.push(r.maps);
            out.params.push(r.params);
        }
        out.notes = cx.notes;
    }
    for (pi, p) in parts.iter_mut().enumerate() {
        let one = uv1.get(pi).filter(|u| u.len() == p.uvs.len());
        out.others.push(one.cloned().unwrap_or_default());
        let Some(&(set, xf)) = usize::try_from(p.material).ok().and_then(|m| spaces.get(m)) else { continue };
        if set == 1 && let Some(u) = one {
            out.others[pi] = std::mem::replace(&mut p.uvs, u.clone());
        }
        if xf != lt::IDENTITY {
            p.uvs.iter_mut().for_each(|uv| *uv = lt::apply(&xf, *uv));
        }
    }
    out
}
