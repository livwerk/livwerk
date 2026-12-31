use crate::anim::Trs;
use crate::model::{Channel, ChannelPath, Clip, Model};
use glam::{Quat, Vec3};

pub const FPS: f32 = 30.0;

const PAIRS: &[(&str, &[&str], &str)] = &[
    ("pelvis", &["下半身"], ""),
    ("spine_01", &["上半身"], "spine_02"),
    ("spine_02", &["上半身2"], "spine_03"),
    ("spine_03", &["上半身3"], "neck_01"),
    ("neck_01", &["首"], "head"),
    ("head", &["頭"], ""),
    ("clavicle*", &["*肩"], "upperarm*"),
    ("upperarm*", &["*腕"], "lowerarm*"),
    ("lowerarm*", &["*ひじ"], "hand*"),
    ("hand*", &["*手首"], "middle_01*"),
    ("thigh*", &["*足", "*足D"], "calf*"),
    ("calf*", &["*ひざ", "*ひざD"], "foot*"),
    ("foot*", &["*足首", "*足首D"], "ball*"),
    ("ball*", &["*つま先", "*足先EX"], ""),
    ("thumb_01*", &["*親指０"], "thumb_02*"),
    ("thumb_02*", &["*親指１"], "thumb_03*"),
    ("thumb_03*", &["*親指２"], ""),
    ("index_01*", &["*人指１"], "index_02*"),
    ("index_02*", &["*人指２"], "index_03*"),
    ("index_03*", &["*人指３"], ""),
    ("middle_01*", &["*中指１"], "middle_02*"),
    ("middle_02*", &["*中指２"], "middle_03*"),
    ("middle_03*", &["*中指３"], ""),
    ("ring_01*", &["*薬指１"], "ring_02*"),
    ("ring_02*", &["*薬指２"], "ring_03*"),
    ("ring_03*", &["*薬指３"], ""),
    ("pinky_01*", &["*小指１"], "pinky_02*"),
    ("pinky_02*", &["*小指２"], "pinky_03*"),
    ("pinky_03*", &["*小指３"], ""),
];

struct Pair {
    src: usize,
    dst: Vec<usize>,
    src_rest_inv: Quat,
    fix: Vec<Quat>,
}

pub struct Plan {
    pairs: Vec<Pair>,
    hip: Option<(usize, usize, f32, Vec3)>,
    pub matched: usize,
    pub missing: Vec<String>,
}

fn world_of(parent: &[i32], local: &[Trs]) -> Vec<(Quat, Vec3)> {
    fn go(i: usize, parent: &[i32], local: &[Trs], out: &mut [Option<(Quat, Vec3)>]) -> (Quat, Vec3) {
        if let Some(w) = out[i] {
            return w;
        }
        let w = if parent[i] >= 0 {
            let (pr, pt) = go(parent[i] as usize, parent, local, out);
            ((pr * local[i].r).normalize(), pt + pr * local[i].t)
        } else {
            (local[i].r, local[i].t)
        };
        out[i] = Some(w);
        w
    }
    let mut out = vec![None; local.len()];
    (0..local.len()).map(|i| go(i, parent, local, &mut out)).collect()
}

fn dst_names(pat: &str, left: bool) -> Vec<String> {
    match pat.strip_prefix('*') {
        Some(base) => vec![format!("{}{base}", if left { "左" } else { "右" }), format!("{base}_{}", if left { "L" } else { "R" })],
        None => vec![pat.to_string()],
    }
}

impl Plan {
    pub fn new(names: &[String], parent: &[i32], rest: &[Trs], model: &Model) -> Plan {
        let lower: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
        let find_src = |n: &str| lower.iter().position(|x| x == n);
        let sw = world_of(parent, rest);
        let dparent: Vec<i32> = model.nodes.iter().map(|n| n.parent).collect();
        let drest: Vec<Trs> = model.nodes.iter().map(|n| Trs { t: n.t, r: n.r, s: n.s }).collect();
        let dw = world_of(&dparent, &drest);
        let mut plan = Plan { pairs: Vec::new(), hip: None, matched: 0, missing: Vec::new() };
        for (row, (spat, dpats, next)) in PAIRS.iter().enumerate() {
            let sides: &[Option<bool>] = if spat.contains('*') { &[Some(true), Some(false)] } else { &[None] };
            for side in sides {
                let sfx = match side {
                    Some(true) => "_l",
                    Some(false) => "_r",
                    None => "",
                };
                let Some(src) = find_src(&spat.replace('*', sfx)) else { continue };
                let dst: Vec<usize> = dpats.iter().filter_map(|p| dst_names(p, side.unwrap_or(true)).iter().find_map(|n| model.node_index(n))).collect();
                if dst.is_empty() {
                    plan.missing.push(dst_names(dpats[0], side.unwrap_or(true))[0].clone());
                    continue;
                }
                let dir = (!next.is_empty())
                    .then(|| {
                        let sn = find_src(&next.replace('*', sfx))?;
                        let (_, dn_pats, _) = PAIRS.iter().find(|p| p.0 == *next)?;
                        let dn = dst_names(dn_pats[0], side.unwrap_or(true)).iter().find_map(|n| model.node_index(n))?;
                        let (a, b) = ((sw[sn].1 - sw[src].1).normalize_or_zero(), (dw[dn].1 - dw[dst[0]].1).normalize_or_zero());
                        (a != Vec3::ZERO && b != Vec3::ZERO).then(|| Quat::from_rotation_arc(b, a))
                    })
                    .flatten();
                let inherit = || {
                    let prev = find_src(&PAIRS[row.checked_sub(1)?].0.replace('*', sfx))?;
                    let p = plan.pairs.iter().find(|p| p.src == prev)?;
                    (next.is_empty() && *spat != "pelvis" && *spat != "head").then(|| p.fix[0] * dw[p.dst[0]].0.inverse())
                };
                let turn = dir.or_else(inherit).unwrap_or(Quat::IDENTITY);
                let fix = dst.iter().map(|d| (turn * dw[*d].0).normalize()).collect();
                plan.pairs.push(Pair { src, dst, src_rest_inv: sw[src].0.inverse(), fix });
                plan.matched += 1;
            }
        }
        let hip_src = find_src("pelvis");
        let hip_dst = ["センター", "下半身"].iter().find_map(|n| model.node_index(n));
        let h = |s: Option<usize>, d: Option<usize>| Some((sw[s?].1.y, dw[d?].1.y));
        let leg = h(find_src("thigh_l"), dst_names("*足", true).iter().find_map(|n| model.node_index(n)));
        if let (Some(s), Some(d)) = (hip_src, hip_dst) {
            let k = leg.filter(|(a, b)| *a > 1e-4 && *b > 1e-4).map_or(1.0, |(a, b)| b / a);
            plan.hip = Some((s, d, k, sw[s].1));
        }
        plan
    }

    pub fn bake(&self, clip: &Clip, name: String, parent: &[i32], rest: &[Trs], model: &Model) -> Clip {
        let n = (clip.duration * FPS).ceil().max(1.0) as usize;
        let times: Vec<f32> = (0..=n).map(|k| (k as f32 / FPS).min(clip.duration)).collect();
        let dparent: Vec<i32> = model.nodes.iter().map(|x| x.parent).collect();
        let mut driver: Vec<Option<(usize, usize)>> = vec![None; model.nodes.len()];
        for (pi, p) in self.pairs.iter().enumerate() {
            for (k, d) in p.dst.iter().enumerate() {
                driver[*d] = Some((pi, k));
            }
        }
        let driven: Vec<usize> = model.order.iter().copied().filter(|i| driver[*i].is_some()).collect();
        let mut rot: Vec<Vec<f32>> = vec![Vec::with_capacity(times.len() * 4); driven.len()];
        let mut hip: Vec<f32> = Vec::new();
        let mut pose = crate::anim::Pose { local: rest.to_vec(), world: Vec::new() };
        let mut dworld: Vec<Quat> = vec![Quat::IDENTITY; model.nodes.len()];
        for &t in &times {
            pose.local.clear();
            pose.local.extend_from_slice(rest);
            pose.apply_clip(clip, t);
            let sw = world_of(parent, &pose.local);
            let mut slot = 0;
            for &i in &model.order {
                let pw = if dparent[i] >= 0 { dworld[dparent[i] as usize] } else { Quat::IDENTITY };
                match driver[i] {
                    Some((pi, k)) => {
                        let p = &self.pairs[pi];
                        let w = ((sw[p.src].0 * p.src_rest_inv) * p.fix[k]).normalize();
                        let l = (pw.inverse() * w).normalize();
                        rot[slot].extend_from_slice(&[l.x, l.y, l.z, l.w]);
                        slot += 1;
                        dworld[i] = w;
                    }
                    None => dworld[i] = (pw * model.nodes[i].r).normalize(),
                }
            }
            if let Some((s, d, k, at0)) = self.hip {
                let v = model.nodes[d].t + (sw[s].1 - at0) * k;
                hip.extend_from_slice(&[v.x, v.y, v.z]);
            }
        }
        let mut channels: Vec<Channel> = driven.iter().zip(rot).map(|(node, values)| Channel { node: *node, path: ChannelPath::Rotation, times: times.clone(), values, step: false }).collect();
        if let Some((_, d, ..)) = self.hip {
            channels.push(Channel { node: d, path: ChannelPath::Translation, times: times.clone(), values: hip, step: false });
        }
        Clip::new(name, clip.duration, channels)
    }
}
