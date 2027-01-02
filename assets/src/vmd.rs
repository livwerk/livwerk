use crate::model::{Channel, ChannelPath, Clip};
use glam::{Quat, Vec3};

pub const FPS: f32 = 30.0;

pub struct BoneKey {
    pub name: String,
    pub frame: u32,
    pub pos: [f32; 3],
    pub rot: [f32; 4],
    pub interp: [u8; 64],
}

pub struct Vmd {
    pub model: String,
    pub bones: Vec<BoneKey>,
    pub morph_keys: usize,
}

pub fn is_vmd(bytes: &[u8]) -> bool {
    bytes.starts_with(b"Vocaloid Motion Data")
}

fn name(raw: &[u8]) -> String {
    let raw = &raw[..raw.iter().position(|b| *b == 0).unwrap_or(raw.len())];
    if raw.is_ascii() {
        return String::from_utf8_lossy(raw).into_owned();
    }
    (0..raw.len().min(2)).find_map(|cut| crate::mmdzip::decode(&raw[..raw.len() - cut], false)).unwrap_or_else(|| String::from_utf8_lossy(raw).into_owned())
}

pub fn read(bytes: &[u8]) -> Result<Vmd, String> {
    if !is_vmd(bytes) {
        return Err("Not a VMD file (it does not start with \"Vocaloid Motion Data\")".into());
    }
    let take = |o: usize, n: usize| bytes.get(o..o + n).ok_or_else(|| format!("The VMD ends at byte {o} ({} bytes in total)", bytes.len()));
    let u32_at = |o: usize| take(o, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let f32_at = |o: usize| take(o, 4).map(|b| f32::from_le_bytes(b.try_into().unwrap()));
    let new = bytes.starts_with(b"Vocaloid Motion Data 0002");
    let name_len = if new { 20 } else { 10 };
    let model = name(take(30, name_len)?);
    let mut o = 30 + name_len;
    let n = u32_at(o)? as usize;
    o += 4;
    if n > bytes.len() / 111 + 1 {
        return Err(format!("The VMD claims {n} bone keyframes, more than the file can hold"));
    }
    let mut bones = Vec::with_capacity(n);
    for _ in 0..n {
        let nm = name(take(o, 15)?);
        let frame = u32_at(o + 15)?;
        let mut v = [0f32; 7];
        for (k, x) in v.iter_mut().enumerate() {
            *x = f32_at(o + 19 + 4 * k)?;
        }
        let interp: [u8; 64] = take(o + 47, 64)?.try_into().unwrap();
        if v.iter().all(|x| x.is_finite()) {
            bones.push(BoneKey { name: nm, frame, pos: [v[0], v[1], v[2]], rot: [v[3], v[4], v[5], v[6]], interp });
        }
        o += 111;
    }
    let morph_keys = u32_at(o).map_or(0, |m| m as usize);
    Ok(Vmd { model, bones, morph_keys })
}

fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let f = |a: f32, b: f32, t: f32| {
        let s = 1.0 - t;
        3.0 * s * s * t * a + 3.0 * s * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        if f(x1, x2, mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    f(y1, y2, 0.5 * (lo + hi))
}

fn ease(k: &BoneKey, axis: usize, x: f32) -> f32 {
    let c = |i: usize| k.interp[axis + 4 * i] as f32 / 127.0;
    let (x1, y1, x2, y2) = (c(0), c(1), c(2), c(3));
    if x1 == y1 && x2 == y2 {
        return x;
    }
    bezier(x1, y1, x2, y2, x)
}

pub fn conv_pos(p: [f32; 3]) -> Vec3 {
    Vec3::new(-p[0] * crate::pmx::UNIT, p[1] * crate::pmx::UNIT, -p[2] * crate::pmx::UNIT)
}

pub fn conv_rot(q: [f32; 4]) -> Quat {
    Quat::from_xyzw(-q[0], q[1], -q[2], q[3]).normalize()
}

pub fn to_clip(v: &Vmd, clip_name: String) -> (Vec<String>, Clip) {
    let mut names: Vec<String> = Vec::new();
    let mut keys: Vec<Vec<&BoneKey>> = Vec::new();
    for k in &v.bones {
        let i = names.iter().position(|n| *n == k.name).unwrap_or_else(|| {
            names.push(k.name.clone());
            keys.push(Vec::new());
            names.len() - 1
        });
        keys[i].push(k);
    }
    let last = v.bones.iter().map(|k| k.frame).max().unwrap_or(0).max(1);
    let duration = last as f32 / FPS;
    let times: Vec<f32> = (0..=last).map(|f| f as f32 / FPS).collect();
    let mut channels = Vec::new();
    for (node, ks) in keys.iter_mut().enumerate() {
        ks.sort_by_key(|k| k.frame);
        ks.dedup_by(|b, a| {
            if a.frame == b.frame {
                std::mem::swap(a, b);
                true
            } else {
                false
            }
        });
        let still = ks.windows(2).all(|w| w[0].pos == w[1].pos && w[0].rot == w[1].rot);
        let moves = ks.iter().any(|k| k.pos != [0.0; 3]);
        let at: Vec<f32> = if still { vec![0.0, duration] } else { times.clone() };
        let (mut rot, mut pos) = (Vec::with_capacity(at.len() * 4), Vec::with_capacity(at.len() * 3));
        for &t in &at {
            let f = t * FPS;
            let j = ks.iter().position(|k| k.frame as f32 >= f).unwrap_or(ks.len() - 1);
            let (q, p) = if j == 0 || ks[j].frame as f32 <= f {
                (conv_rot(ks[j].rot), conv_pos(ks[j].pos))
            } else {
                let (a, b) = (ks[j - 1], ks[j]);
                let x = (f - a.frame as f32) / (b.frame - a.frame) as f32;
                let (pa, pb) = (conv_pos(a.pos), conv_pos(b.pos));
                let p = Vec3::new(pa.x + (pb.x - pa.x) * ease(b, 0, x), pa.y + (pb.y - pa.y) * ease(b, 1, x), pa.z + (pb.z - pa.z) * ease(b, 2, x));
                let (qa, mut qb) = (conv_rot(a.rot), conv_rot(b.rot));
                if qa.dot(qb) < 0.0 {
                    qb = -qb;
                }
                (qa.slerp(qb, ease(b, 3, x)).normalize(), p)
            };
            rot.extend_from_slice(&[q.x, q.y, q.z, q.w]);
            pos.extend_from_slice(&[p.x, p.y, p.z]);
        }
        channels.push(Channel { node, path: ChannelPath::Rotation, times: at.clone(), values: rot, step: false });
        if moves {
            channels.push(Channel { node, path: ChannelPath::Translation, times: at, values: pos, step: false });
        }
    }
    (names, Clip::new(clip_name, duration, channels))
}
