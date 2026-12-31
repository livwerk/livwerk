use crate::blend::View;
use crate::cmd_blend::layers;
use engine_api::ApiError;

pub struct ArmMod {
    pub target: u64,
    pub deformflag: i64,
    pub mask: String,
    pub before: Vec<String>,
    pub after: Vec<String>,
    pub count: usize,
}

pub fn arm_mod(ob: &View) -> Result<Option<ArmMod>, ApiError> {
    let b = ob.b;
    let (mut got, mut before, mut after, mut count): (Option<ArmMod>, Vec<String>, Vec<String>, usize) = (None, Vec::new(), Vec::new(), 0);
    for (st, md) in ob.list_at("modifiers", "ModifierData", 1000)? {
        if md.int("mode")? & 3 == 0 {
            continue;
        }
        let short = st.strip_suffix("ModifierData").unwrap_or(st).to_string();
        if st == "ArmatureModifierData" {
            let Some(am) = b.view_as(b.addr_at(md.at), "ArmatureModifierData")? else { continue };
            let target = am.ptr("object")?;
            if target == 0 {
                continue;
            }
            count += 1;
            if got.is_none() {
                got = Some(ArmMod { target, deformflag: am.int("deformflag")?, mask: am.text("defgrp_name")?, before: Vec::new(), after: Vec::new(), count: 0 });
                continue;
            }
        }
        if got.is_none() { before.push(short) } else { after.push(short) }
    }
    Ok(got.map(|g| ArmMod { before, after, count, ..g }))
}

pub fn mirrors_before_armature<'a>(ob: &View<'a>) -> Result<Vec<View<'a>>, ApiError> {
    let b = ob.b;
    let mut out = Vec::new();
    for (st, md) in ob.list_at("modifiers", "ModifierData", 1000)? {
        if md.int("mode")? & 3 == 0 {
            continue;
        }
        if st == "ArmatureModifierData" {
            if b.view_as(b.addr_at(md.at), "ArmatureModifierData")?.is_some_and(|am| am.ptr("object").unwrap_or(0) != 0) {
                return Ok(out);
            }
        } else if st == "MirrorModifierData" {
            if let Some(mm) = b.view_as(b.addr_at(md.at), "MirrorModifierData")? {
                out.push(mm);
            }
        }
    }
    Ok(Vec::new())
}

pub fn groups(ob: &View, me: &View) -> Result<Vec<String>, ApiError> {
    let owner = if me.has("vertex_group_names") { (me, "vertex_group_names") } else { (ob, "defbase") };
    owner.0.list(owner.1, "bDeformGroup", 100_000)?.iter().map(|g| g.text("name")).collect()
}

pub fn dverts(me: &View) -> Result<Option<Vec<Vec<(u32, f32)>>>, ApiError> {
    let Some(cd) = me.pick(&["vert_data", "vdata"]) else { return Ok(None) };
    let Some((_, _, layer, _)) = layers(&me.sub(cd)?)?.into_iter().find(|l| l.1 == 2) else { return Ok(None) };
    let mut out = Vec::new();
    for dv in layer.array("data", "MDeformVert")? {
        let n = dv.int("totweight")?.clamp(0, 4096) as usize;
        let mut ws = Vec::with_capacity(n);
        for w in dv.array("dw", "MDeformWeight")?.into_iter().take(n) {
            ws.push((w.int("def_nr")?.max(0) as u32, w.f32("weight")?));
        }
        out.push(ws);
    }
    Ok(Some(out))
}

#[derive(Default)]
pub struct Stats {
    pub verts: usize,
    pub unbound: usize,
    pub over4: usize,
    pub lost_max: f32,
    pub max_influences: usize,
    pub stray_groups: usize,
}

pub fn resolve(dv: &[Vec<(u32, f32)>], bone_of: &[Option<u16>]) -> (Vec<Vec<(u16, f32)>>, usize) {
    let mut used_stray = vec![false; bone_of.len()];
    let out = dv
        .iter()
        .map(|ws| {
            let mut hit: Vec<(u16, f32)> = Vec::new();
            for (g, w) in ws {
                match bone_of.get(*g as usize).copied().flatten() {
                    Some(j) if *w > 0.0 => hit.push((j, *w)),
                    None if *w > 0.0 => {
                        if let Some(u) = used_stray.get_mut(*g as usize) {
                            *u = true;
                        }
                    }
                    _ => {}
                }
            }
            hit
        })
        .collect();
    (out, used_stray.iter().filter(|x| **x).count())
}

pub fn cap(mut hit: Vec<(u16, f32)>, st: &mut Stats) -> ([u16; 4], [f32; 4]) {
    st.verts += 1;
    st.max_influences = st.max_influences.max(hit.len());
    let total: f32 = hit.iter().map(|h| h.1).sum();
    if total <= 1e-4 {
        st.unbound += 1;
        return ([0u16; 4], [1.0, 0.0, 0.0, 0.0]);
    }
    hit.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    if hit.len() > 4 {
        st.over4 += 1;
        let kept: f32 = hit[..4].iter().map(|h| h.1).sum();
        st.lost_max = st.lost_max.max(1.0 - kept / total);
        hit.truncate(4);
    }
    let kept: f32 = hit.iter().map(|h| h.1).sum();
    let (mut j, mut w) = ([0u16; 4], [0f32; 4]);
    for (k, h) in hit.iter().enumerate() {
        (j[k], w[k]) = (h.0, h.1 / kept);
    }
    (j, w)
}

pub fn flip_side(name: &str) -> String {
    let b = name.as_bytes();
    if b.len() < 3 {
        return name.to_string();
    }
    let (base, number) = match (b[b.len() - 1].is_ascii_digit(), name.rfind('.')) {
        (true, Some(i)) if b.get(i + 1).is_some_and(u8::is_ascii_digit) => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let (s, len) = (base.as_bytes(), base.len());
    let sep = |c: u8| matches!(c, b'.' | b' ' | b'-' | b'_');
    let swap = |c: u8| match c {
        b'l' => Some("r"),
        b'r' => Some("l"),
        b'L' => Some("R"),
        b'R' => Some("L"),
        _ => None,
    };
    if len > 1 && sep(s[len - 2]) {
        if let Some(r) = swap(s[len - 1]) {
            return format!("{}{r}{number}", &base[..len - 1]);
        }
    }
    if len > 1 && sep(s[1]) {
        if let Some(r) = swap(s[0]) {
            return format!("{r}{}{number}", &base[1..]);
        }
    }
    if len > 5 {
        let low = base.to_ascii_lowercase();
        for (word, n) in [("right", 5usize), ("left", 4)] {
            if let Some(i) = low.find(word).filter(|i| *i == 0 || *i == len - n) {
                let rep = match (word, s[i], s[i + 1]) {
                    ("right", b'r', _) => "left",
                    ("right", _, b'I') => "LEFT",
                    ("right", _, _) => "Left",
                    (_, b'l', _) => "right",
                    (_, _, b'E') => "RIGHT",
                    _ => "Right",
                };
                return format!("{}{rep}{}{number}", &base[..i], &base[i + n..]);
            }
        }
    }
    name.to_string()
}

pub fn flip_map(groups: &[String]) -> Vec<usize> {
    (0..groups.len())
        .map(|g| {
            let f = flip_side(&groups[g]);
            if f == groups[g] { g } else { groups.iter().position(|x| *x == f).unwrap_or(g) }
        })
        .collect()
}

pub fn flip_merged(ws: &[(u32, f32)], flip: &[usize]) -> Vec<(u32, f32)> {
    let mut out = ws.to_vec();
    for i in 0..ws.len() {
        let g = out[i].0 as usize;
        let Some(&f) = flip.get(g).filter(|f| **f != g) else { continue };
        let k = match out.iter().position(|x| x.0 as usize == f) {
            Some(k) => k,
            None => {
                out.push((f as u32, 0.0));
                out.len() - 1
            }
        };
        let w = 0.5 * (out[k].1 + out[i].1);
        (out[k].1, out[i].1) = (w, w);
    }
    out
}
