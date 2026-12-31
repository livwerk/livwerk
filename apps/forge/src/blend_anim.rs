use crate::blend::{Blend, View};
use crate::blend_assets::ptrs;
use crate::cmd_blend::id_name;
use engine_api::ApiError;

pub struct Key {
    pub h1: [f32; 2],
    pub p: [f32; 2],
    pub h2: [f32; 2],
    pub ipo: i64,
}

pub struct Curve {
    pub slot: i64,
    pub path: String,
    pub index: i64,
    pub keys: Vec<Key>,
    pub samples: Vec<[f32; 2]>,
    pub extend: i64,
    pub muted: bool,
    pub mods: usize,
    pub mods_bad: usize,
    pub fmods: Vec<crate::blend_fmod::FMod>,
    pub flag: i64,
}

pub struct Act {
    pub addr: u64,
    pub name: String,
    pub layered: bool,
    pub slots: Vec<(i64, String)>,
    pub layers: usize,
    pub strips: usize,
    pub curves: Vec<Curve>,
}

pub(crate) fn curve(f: &View, slot: i64) -> Result<Curve, ApiError> {
    let n = f.int("totvert")?.clamp(0, 50_000_000) as usize;
    let mut keys = Vec::new();
    for k in f.array("bezt", "BezTriple")?.into_iter().take(n) {
        let v = k.f32n("vec", 9)?;
        keys.push(Key { h1: [v[0], v[1]], p: [v[3], v[4]], h2: [v[6], v[7]], ipo: k.int("ipo")? });
    }
    let mut samples = Vec::new();
    if keys.is_empty() {
        for p in f.array("fpt", "FPoint")?.into_iter().take(n) {
            let v = p.f32n("vec", 2)?;
            samples.push([v[0], v[1]]);
        }
    }
    let fmods = crate::blend_fmod::read(f)?;
    Ok(Curve {
        slot,
        path: f.cstr("rna_path")?.unwrap_or_default(),
        index: f.int("array_index")?,
        keys,
        samples,
        extend: f.int("extend")?,
        muted: f.int("flag")? & ((1 << 4) | (1 << 10)) != 0,
        mods: fmods.len(),
        mods_bad: fmods.iter().filter(|m| matches!(m.kind, crate::blend_fmod::Kind::Other)).count(),
        fmods,
        flag: f.int("flag")?,
    })
}

fn count(v: &View, name: &str) -> Result<usize, ApiError> {
    Ok(v.int(name)?.clamp(0, 10_000_000) as usize)
}

pub fn actions(b: &Blend) -> Result<Vec<Act>, ApiError> {
    let mut out = Vec::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"AC\0\0") {
        let ac = b.view(k, 0)?;
        let (mut curves, mut slots, mut layers, mut strips) = (Vec::new(), Vec::new(), 0usize, 0usize);
        if ac.has("layer_array") {
            let data = ptrs(b, ac.ptr("strip_keyframe_data_array")?, count(&ac, "strip_keyframe_data_array_num")?);
            let bag_ty = if b.dna.find("ActionChannelbag").is_some() { "ActionChannelbag" } else { "ActionChannelBag" };
            for la in ptrs(b, ac.ptr("layer_array")?, count(&ac, "layer_array_num")?) {
                let Some(layer) = b.view_as(la, "ActionLayer")? else { continue };
                layers += 1;
                for sa in ptrs(b, layer.ptr("strip_array")?, count(&layer, "strip_array_num")?) {
                    let Some(strip) = b.view_as(sa, "ActionStrip")? else { continue };
                    strips += 1;
                    let Some(kd) = data.get(strip.int("data_index")?.max(0) as usize).copied() else { continue };
                    let Some(kd) = b.view_as(kd, "ActionStripKeyframeData")? else { continue };
                    for ba in ptrs(b, kd.ptr("channelbag_array")?, count(&kd, "channelbag_array_num")?) {
                        let Some(bag) = b.view_as(ba, bag_ty)? else { continue };
                        let slot = bag.int("slot_handle")?;
                        for fa in ptrs(b, bag.ptr("fcurve_array")?, count(&bag, "fcurve_array_num")?) {
                            if let Some(f) = b.view_as(fa, "FCurve")? {
                                curves.push(curve(&f, slot)?);
                            }
                        }
                    }
                }
            }
            for sa in ptrs(b, ac.ptr("slot_array")?, count(&ac, "slot_array_num")?) {
                if let Some(s) = b.view_as(sa, "ActionSlot")? {
                    slots.push((s.int("handle")?, s.text(s.pick(&["identifier", "name"]).unwrap_or("name"))?));
                }
            }
        }
        let layered = !curves.is_empty() || layers > 0;
        if curves.is_empty() {
            for f in ac.list("curves", "FCurve", 10_000_000)? {
                curves.push(curve(&f, 0)?);
            }
        }
        out.push(Act { addr: k.old, name: id_name(&ac)?, layered, slots, layers, strips, curves });
    }
    Ok(out)
}

fn bez(a: f64, b: f64, c: f64, d: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
}

impl Curve {
    pub fn range(&self) -> Option<(f32, f32)> {
        if let (Some(a), Some(z)) = (self.keys.first(), self.keys.last()) {
            return Some((a.p[0], z.p[0]));
        }
        Some((self.samples.first()?[0], self.samples.last()?[0]))
    }

    pub fn eval_keys(&self, t: f32) -> f32 {
        if self.keys.is_empty() {
            return self.eval_samples(t);
        }
        let k = &self.keys;
        let n = k.len();
        if t <= k[0].p[0] {
            return self.outside(0, 1, t);
        }
        if t >= k[n - 1].p[0] {
            return self.outside(n - 1, n.saturating_sub(2), t);
        }
        let i = k.partition_point(|x| x.p[0] <= t);
        let (a, b) = (&k[i - 1], &k[i]);
        if a.p[0] == t {
            return a.p[1];
        }
        match if self.flag & (1 << 12) != 0 { 0 } else { a.ipo } {
            0 => a.p[1],
            2 => {
                let (v1, mut v2, mut v3, v4) = (a.p.map(f64::from), a.h2.map(f64::from), b.h1.map(f64::from), b.p.map(f64::from));
                if (v1[1] - v4[1]).abs() < f32::EPSILON as f64 && (v2[1] - v3[1]).abs() < f32::EPSILON as f64 && (v3[1] - v4[1]).abs() < f32::EPSILON as f64 {
                    return v1[1] as f32;
                }
                let (h1, h2) = ([v1[0] - v2[0], v1[1] - v2[1]], [v4[0] - v3[0], v4[1] - v3[1]]);
                let (len, l1, l2) = (v4[0] - v1[0], h1[0].abs(), h2[0].abs());
                if l1 + l2 != 0.0 {
                    if l1 > len {
                        let f = len / l1;
                        v2 = [v1[0] - f * h1[0], v1[1] - f * h1[1]];
                    }
                    if l2 > len {
                        let f = len / l2;
                        v3 = [v4[0] - f * h2[0], v4[1] - f * h2[1]];
                    }
                }
                let (mut lo, mut hi) = (0.0f64, 1.0f64);
                for _ in 0..64 {
                    let mid = 0.5 * (lo + hi);
                    if bez(v1[0], v2[0], v3[0], v4[0], mid) < t as f64 { lo = mid } else { hi = mid }
                }
                bez(v1[1], v2[1], v3[1], v4[1], 0.5 * (lo + hi)) as f32
            }
            _ => {
                let span = b.p[0] - a.p[0];
                if span.abs() < 1e-12 { a.p[1] } else { a.p[1] + (b.p[1] - a.p[1]) * (t - a.p[0]) / span }
            }
        }
    }

    fn outside(&self, e: usize, nb: usize, t: f32) -> f32 {
        let k = &self.keys;
        let end = &k[e];
        if self.extend == 0 || end.ipo == 0 || t == end.p[0] {
            return end.p[1];
        }
        let dx = end.p[0] - t;
        let (run, rise) = if end.ipo == 1 {
            if k.len() == 1 {
                return end.p[1];
            }
            (k[nb].p[0] - end.p[0], k[nb].p[1] - end.p[1])
        } else {
            let h = if e == 0 { end.h1 } else { end.h2 };
            (end.p[0] - h[0], end.p[1] - h[1])
        };
        if run == 0.0 { end.p[1] } else { end.p[1] - rise / run * dx }
    }

    fn eval_samples(&self, t: f32) -> f32 {
        let s = &self.samples;
        if s.is_empty() {
            return 0.0;
        }
        let i = s.partition_point(|x| x[0] <= t);
        if i == 0 {
            return s[0][1];
        }
        if i >= s.len() {
            return s[s.len() - 1][1];
        }
        let (a, b) = (s[i - 1], s[i]);
        let span = b[0] - a[0];
        if span.abs() < 1e-12 { a[1] } else { a[1] + (b[1] - a[1]) * (t - a[0]) / span }
    }
}
