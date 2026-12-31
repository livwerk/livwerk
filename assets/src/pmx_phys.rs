use crate::pmx_read::{Pmx, R};
use crate::sway::{Sway, SwayChain, SwayCollider};

pub struct Rigid {
    pub name: String,
    pub bone: i32,
    pub shape: u8,
    pub size: [f32; 3],
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub mode: u8,
}

pub(crate) fn read(r: &mut R, bi: u8, moi: u8, ri: u8) -> Result<(Vec<Rigid>, Vec<(i32, i32)>), String> {
    for _ in 0..r.len()? {
        r.str()?;
        r.str()?;
        r.u8()?;
        for _ in 0..r.len()? {
            let morph = r.u8()? == 1;
            r.idx(if morph { moi } else { bi }, false)?;
        }
    }
    let n = r.len()?;
    let mut rigids = Vec::with_capacity(n.min(1 << 14));
    for _ in 0..n {
        let name = r.str()?;
        r.str()?;
        let bone = r.idx(bi, false)?;
        r.take(1 + 2)?;
        let shape = r.u8()?;
        let (size, pos, rot) = (r.fs::<3>()?, r.fs::<3>()?, r.fs::<3>()?);
        r.take(4 * 5)?;
        let mode = r.u8()?;
        rigids.push(Rigid { name, bone, shape, size, pos, rot, mode });
    }
    let n = r.len()?;
    let mut joints = Vec::with_capacity(n.min(1 << 14));
    for _ in 0..n {
        r.str()?;
        r.str()?;
        r.u8()?;
        joints.push((r.idx(ri, false)?, r.idx(ri, false)?));
        r.take(12 * 8)?;
    }
    Ok((rigids, joints))
}

const U: f32 = 0.08;

fn axis_of(rot: [f32; 3]) -> char {
    let (sx, cx, sy, cy, sz, cz) = (rot[0].sin(), rot[0].cos(), rot[1].sin(), rot[1].cos(), rot[2].sin(), rot[2].cos());
    let v = [-sz, cz, 0.0];
    let v = [v[0], v[1] * cx - v[2] * sx, v[1] * sx + v[2] * cx];
    let v = [(v[0] * cy + v[2] * sy).abs(), v[1].abs(), (-v[0] * sy + v[2] * cy).abs()];
    if v[0] > v[1] && v[0] > v[2] {
        'x'
    } else if v[2] > v[1] {
        'z'
    } else {
        'y'
    }
}

pub fn sway(pmx: &Pmx) -> Option<Sway> {
    let nb = pmx.bones.len();
    let bone = |i: i32| (i >= 0 && (i as usize) < nb).then_some(i as usize);
    let (mut dynamic, mut body) = (vec![false; nb], vec![usize::MAX; nb]);
    for (k, r) in pmx.rigids.iter().enumerate() {
        let Some(b) = bone(r.bone) else { continue };
        if r.mode != 0 {
            dynamic[b] = true;
        }
        if body[b] == usize::MAX || r.mode != 0 {
            body[b] = k;
        }
    }
    if !dynamic.iter().any(|d| *d) {
        return None;
    }
    let parent = |i: usize| bone(pmx.bones[i].parent);
    let hairy = |s: &str| ["髪", "发", "髮", "hair", "辫", "辮"].iter().any(|k| s.to_lowercase().contains(k));
    let on_head = |mut i: usize| {
        for _ in 0..nb {
            if pmx.bones[i].name == "頭" || pmx.bones[i].name.eq_ignore_ascii_case("head") {
                return true;
            }
            match parent(i) {
                Some(p) => i = p,
                None => break,
            }
        }
        false
    };
    let mut has_dynamic_child = vec![false; nb];
    for i in 0..nb {
        if let Some(p) = parent(i).filter(|_| dynamic[i]) {
            has_dynamic_child[p] = true;
        }
    }
    let mut chains = Vec::new();
    for i in 0..nb {
        if !dynamic[i] || parent(i).is_some_and(|p| dynamic[p]) {
            continue;
        }
        let name = &pmx.bones[i].name;
        let r = &pmx.rigids[body[i]];
        let radius = if r.shape == 1 { r.size[0].min(r.size[2]) } else { r.size[0] } * U;
        chains.push(SwayChain { root: name.clone(), head: hairy(name) || hairy(&r.name) || on_head(i), radius: radius.clamp(0.004, 0.03), single: !has_dynamic_child[i] });
    }
    let mut colliders = Vec::new();
    for r in &pmx.rigids {
        let Some(b) = bone(r.bone).filter(|_| r.mode == 0 && r.shape != 1) else { continue };
        let bp = pmx.bones[b].pos;
        let center = [-(r.pos[0] - bp[0]) * U, (r.pos[1] - bp[1]) * U, -(r.pos[2] - bp[2]) * U];
        let (height, direction) = if r.shape == 0 { (0.0, 'y') } else { ((r.size[1] + 2.0 * r.size[0]) * U, axis_of(r.rot)) };
        colliders.push(SwayCollider { name: r.name.clone(), bone: pmx.bones[b].name.clone(), radius: r.size[0] * U, height, direction, center });
    }
    let (mut links, mut head_links) = (Vec::new(), Vec::new());
    for &(a, b) in &pmx.joints {
        let of = |k: i32| (k >= 0).then(|| pmx.rigids.get(k as usize)).flatten().filter(|r| r.mode != 0).and_then(|r| bone(r.bone));
        if let (Some(x), Some(y)) = (of(a), of(b)) {
            if x != y && parent(x) != Some(y) && parent(y) != Some(x) {
                let on = |i: usize| on_head(i) || hairy(&pmx.bones[i].name);
                (if on(x) && on(y) { &mut head_links } else { &mut links }).push((pmx.bones[x].name.clone(), pmx.bones[y].name.clone()));
            }
        }
    }
    Some(Sway { chains, colliders, links, head_links })
}
