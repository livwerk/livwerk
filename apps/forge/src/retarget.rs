use crate::clip::Clip;
use crate::ik::{self, arc, conj, rot_of};
use crate::q::{self, Q};
use crate::rig::{Local, Rig};
use engine_core_base::fm;
use engine_core_mesh::v::*;

fn finger(c: &str) -> String {
    const F: [&str; 5] = ["thumb", "index", "middle", "ring", "pinky"];
    let c = c.strip_prefix("hand").filter(|r| F.iter().chain(&["little"]).any(|f| r.starts_with(f))).unwrap_or(c).replace("little", "pinky");
    for f in F {
        if let Some(d) = c.strip_prefix(f).filter(|d| !d.is_empty() && d.chars().all(|x| x.is_ascii_digit())) {
            return format!("{f}{}", d.trim_start_matches('0'));
        }
    }
    c
}

pub fn canon(name: &str) -> String {
    let mut s = name.to_string();
    for sep in [':', '|'] {
        if let Some(k) = s.rfind(sep) {
            s = s[k + 1..].to_string();
        }
    }
    let mut s = s.to_lowercase();
    for p in ["mixamorig", "bip01", "bip001", "j_bip_c_", "j_bip_l_", "j_bip_r_", "def-", "def_", "cf_j_", "cf_"] {
        if let Some(r) = s.strip_prefix(p) {
            s = r.to_string();
        }
    }
    let camel = name.trim_end_matches(|c: char| c.is_ascii_digit()).strip_suffix(['L', 'R']).is_some_and(|h| h.ends_with(|c: char| c.is_ascii_lowercase()));
    if camel && !s.contains("left") && !s.contains("right") {
        let cut = s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        s.insert(cut - 1, '_');
    }
    let side = if s.contains("left") || s.starts_with("l_") || s.ends_with("_l") || s.ends_with(".l") || s.starts_with("l.") || s.contains('左') || name.starts_with("J_Bip_L_") {
        "l"
    } else if s.contains("right") || s.starts_with("r_") || s.ends_with("_r") || s.ends_with(".r") || s.starts_with("r.") || s.contains('右') || name.starts_with("J_Bip_R_") {
        "r"
    } else {
        ""
    };
    let mut core = s.replace("left", "").replace("right", "");
    for p in ["l_", "r_", "l.", "r."] {
        if let Some(r) = core.strip_prefix(p) {
            core = r.to_string();
        }
    }
    for p in ["_l", "_r", ".l", ".r"] {
        if let Some(r) = core.strip_suffix(p) {
            core = r.to_string();
        }
    }
    let core: String = core.chars().filter(|c| c.is_alphanumeric() && *c != '左' && *c != '右').collect();
    let core = finger(&core);
    const ALIAS: &[(&str, &str)] = &[
        ("pelvis", "hips"), ("hip", "hips"), ("下半身", "hips"),
        ("spine01", "spine"), ("spine02", "chest"), ("spine03", "upperchest"), ("上半身3", "upperchest"),
        ("armup00", "upperarm"), ("armlow01", "lowerarm"), ("legup00", "thigh"), ("leglow01", "calf"), ("foot01", "foot"), ("toes01", "toe"), ("ball", "toe"), ("neck01", "neck"),
        ("spine1", "chest"), ("spine2", "upperchest"), ("上半身", "spine"), ("上半身2", "chest"), ("首", "neck"), ("頭", "head"),
        ("upleg", "thigh"), ("upperleg", "thigh"), ("thighs", "thigh"), ("足", "thigh"),
        ("leg", "calf"), ("lowerleg", "calf"), ("shin", "calf"), ("knee", "calf"), ("ひざ", "calf"),
        ("足首", "foot"), ("ankle", "foot"), ("toebase", "toe"), ("toes", "toe"), ("つま先", "toe"),
        ("clavicle", "shoulder"), ("collar", "shoulder"), ("肩", "shoulder"),
        ("arm", "upperarm"), ("腕", "upperarm"), ("forearm", "lowerarm"), ("elbow", "lowerarm"), ("ひじ", "lowerarm"), ("手首", "hand"), ("wrist", "hand"),
    ];
    let core = ALIAS.iter().find(|(a, _)| *a == core).map(|(_, b)| b.to_string()).unwrap_or(core);
    format!("{core}{}", if side.is_empty() { String::new() } else { format!(".{side}") })
}

pub fn pairs(src: &Rig, dst: &Rig, map: &[(String, String)]) -> Vec<(usize, usize)> {
    if !map.is_empty() {
        return map.iter().filter_map(|(a, b)| Some((src.find(a)?, dst.find(b)?))).collect();
    }
    let (mut used_s, mut used_d) = (vec![false; src.bones.len()], vec![false; dst.bones.len()]);
    let mut out = Vec::new();
    for (j, b) in dst.bones.iter().enumerate() {
        if let Some(i) = src.bones.iter().position(|x| x.name.eq_ignore_ascii_case(&b.name)) {
            if !used_s[i] {
                (used_s[i], used_d[j]) = (true, true);
                out.push((i, j));
            }
        }
    }
    let sc: Vec<String> = src.bones.iter().map(|b| canon(&b.name)).collect();
    for (j, b) in dst.bones.iter().enumerate().filter(|(j, _)| !used_d[*j]) {
        let c = canon(&b.name);
        if let Some(i) = (0..sc.len()).find(|i| !used_s[*i] && sc[*i] == c) {
            used_s[i] = true;
            out.push((i, j));
        }
    }
    out.sort_by_key(|p| p.1);
    out
}

fn below(rig: &Rig, a: usize, mut b: usize) -> Option<usize> {
    let mut n = 0;
    while rig.bones[b].parent >= 0 {
        b = rig.bones[b].parent as usize;
        n += 1;
        if b == a {
            return Some(n);
        }
    }
    None
}

fn pair_dirs(src: &Rig, dst: &Rig, sw0: &[Xf], dw0: &[Xf], pairs: &[(usize, usize)], k: usize) -> Option<(V3, V3)> {
    let (s, d) = pairs[k];
    let kids: Vec<(usize, usize, usize)> = pairs.iter().filter_map(|&(s2, d2)| Some((below(src, s, s2)?, s2, below(dst, d, d2).map(|_| d2)?))).collect();
    let near = kids.iter().map(|x| x.0).min()?;
    let nearest: Vec<_> = kids.iter().filter(|x| x.0 == near).collect();
    let [one] = nearest.as_slice() else { return None };
    let (s2, d2) = (one.1, one.2);
    let (vs, vd) = (sub(sw0[s2].t, sw0[s].t), sub(dw0[d2].t, dw0[d].t));
    (len(vs) > 1e-3 && len(vd) > 1e-3).then(|| (norm(vs), norm(vd)))
}

fn facing(rig: &Rig, world: &[Xf]) -> Option<V3> {
    let mut left = [0.0f32; 3];
    for core in ["upperarm", "thigh", "shoulder", "hand", "foot"] {
        let find = |side: &str| (0..rig.bones.len()).find(|i| canon(&rig.bones[*i].name) == format!("{core}.{side}"));
        if let (Some(l), Some(r)) = (find("l"), find("r")) {
            left = add(left, sub(world[l].t, world[r].t));
        }
    }
    let f = cross(Y, [left[0], 0.0, left[2]]);
    (len(f) > 1e-4).then(|| norm(f))
}

fn yaw_between(a: V3, b: V3) -> Q {
    let deg = fm::atan2f(dot(cross(a, b), Y), dot(a, b)).to_degrees();
    let r = q::axis_angle(Y, deg);
    if dist(q::rotate(r, a), b) <= dist(q::rotate(conj(r), a), b) { r } else { conj(r) }
}

pub struct Out {
    pub times: Vec<f32>,
    pub frames: Vec<Vec<Local>>,
    pub pairs: Vec<(usize, usize)>,
    pub scale: f32,
}

pub fn run(src: &Rig, dst: &Rig, clip: &Clip, pairs: &[(usize, usize)], root: Option<(usize, usize)>, scale: Option<f32>, fps: f32) -> Out {
    let (sw0, dw0) = (src.rest_world(), dst.rest_world());
    let turn = match (facing(src, &sw0), facing(dst, &dw0)) { (Some(a), Some(b)) => yaw_between(a, b), _ => q::QID };
    let align: Vec<Q> = (0..pairs.len()).map(|k| match pair_dirs(src, dst, &sw0, &dw0, pairs, k) { Some((vs, vd)) => arc(vd, q::rotate(turn, vs)), None => q::QID }).collect();
    let (srest_r, drest_r): (Vec<Q>, Vec<Q>) = (sw0.iter().map(|m| rot_of(*m)).collect(), dw0.iter().map(|m| rot_of(*m)).collect());
    let root = root.or_else(|| pairs.iter().copied().find(|p| canon(&src.bones[p.0].name) == "hips")).or_else(|| pairs.first().copied());
    let scale = scale.unwrap_or_else(|| match root {
        Some((s, d)) if sw0[s].t[1].abs() > 1e-3 && dw0[d].t[1] / sw0[s].t[1] > 0.0 => dw0[d].t[1] / sw0[s].t[1],
        _ => 1.0,
    });
    let carry = root.map(|(_, d)| {
        let mut c = d;
        while dst.bones[c].parent >= 0 && dw0[dst.bones[c].parent as usize].t[1] > 0.3 * dw0[d].t[1] {
            c = dst.bones[c].parent as usize;
        }
        c
    });
    let times = ik::frame_times(clip.duration.max(1e-3), fps);
    let mut frames = Vec::with_capacity(times.len());
    let mut of_dst: Vec<Option<usize>> = vec![None; dst.bones.len()];
    for (k, p) in pairs.iter().enumerate() {
        of_dst[p.1] = Some(k);
    }
    for &t in &times {
        let sl = clip.pose(src, t);
        let sw = src.world(&sl);
        let mut local = dst.rest_local();
        let mut world_r: Vec<Q> = vec![q::QID; dst.bones.len()];
        for d in 0..dst.bones.len() {
            let parent = dst.bones[d].parent;
            let pr = if parent >= 0 { world_r[parent as usize] } else { q::QID };
            if let Some(k) = of_dst[d] {
                let s = pairs[k].0;
                let delta = q::mul(turn, q::mul(q::mul(rot_of(sw[s]), conj(srest_r[s])), conj(turn)));
                let want = q::normalize(q::mul(delta, q::mul(align[k], drest_r[d])));
                local[d].1 = q::normalize(q::mul(conj(pr), want));
            }
            world_r[d] = q::normalize(q::mul(pr, local[d].1));
        }
        if let (Some((s, _)), Some(d)) = (root, carry) {
            let moved = mul(q::rotate(turn, sub(sw[s].t, sw0[s].t)), scale);
            let p = dst.bones[d].parent;
            let inv = if p >= 0 { dst.world(&local)[p as usize].inverse().unwrap_or(Xf::ID) } else { Xf::ID };
            local[d].0 = add(dst.bones[d].t, inv.dir(moved));
        }
        frames.push(local);
    }
    Out { times, frames, pairs: pairs.to_vec(), scale }
}
