use crate::blend::{Blend, View};
use crate::blend_anim::Curve;
use crate::blend_expr::Ex;
use crate::blend_rig::{BBone, Chan};
use engine_api::ApiError;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Prop {
    Loc(usize, u8),
    Eul(usize, u8),
    Quat(usize, u8),
    AxisAngle(usize, u8),
    Scale(usize, u8),
    Custom(usize, String),
    ConInfluence(usize, usize),
    ConMute(usize, usize),
    ConEnabled(usize, usize),
    ConPole(usize, usize),
    ConHeadTail(usize, usize),
    ConWeight(usize, usize, usize),
    IkLock(usize, u8),
    IkStiff(usize, u8),
    IkStretch(usize),
    Bend(usize, u8),
    Other,
}

impl Prop {
    pub fn bone(&self) -> Option<usize> {
        Some(match self {
            Prop::Loc(b, _) | Prop::Eul(b, _) | Prop::Quat(b, _) | Prop::AxisAngle(b, _) | Prop::Scale(b, _) | Prop::Custom(b, _) | Prop::ConInfluence(b, _) | Prop::ConMute(b, _) | Prop::ConEnabled(b, _) | Prop::ConPole(b, _) | Prop::ConHeadTail(b, _) | Prop::ConWeight(b, _, _) | Prop::IkLock(b, _) | Prop::IkStiff(b, _) | Prop::IkStretch(b) | Prop::Bend(b, _) => *b,
            Prop::Other => return None,
        })
    }
    pub fn is_chan(&self) -> bool {
        matches!(self, Prop::Loc(..) | Prop::Eul(..) | Prop::Quat(..) | Prop::AxisAngle(..) | Prop::Scale(..))
    }
    pub fn is_con(&self) -> bool {
        matches!(self, Prop::ConInfluence(..) | Prop::ConMute(..) | Prop::ConEnabled(..) | Prop::ConPole(..) | Prop::ConHeadTail(..) | Prop::ConWeight(..))
    }
}

pub fn split_bone_path(path: &str) -> Option<(String, &str)> {
    let rest = path.strip_prefix("pose.bones[\"")?;
    let (mut name, mut esc) = (String::new(), false);
    for (i, c) in rest.char_indices() {
        if esc {
            name.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            return Some((name, rest[i + 1..].strip_prefix(']')?));
        } else {
            name.push(c);
        }
    }
    None
}

fn quoted(s: &str) -> Option<(&str, &str)> {
    let s = s.strip_prefix("[\"")?;
    let e = s.find("\"]")?;
    Some((&s[..e], &s[e + 2..]))
}

fn component(s: &str, four: bool) -> Option<Option<u8>> {
    if s.is_empty() {
        return Some(None);
    }
    if let Some(n) = s.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
        return n.parse::<u8>().ok().map(Some);
    }
    let k = match (s, four) {
        (".w", true) => 0,
        (".x", true) => 1,
        (".y", true) => 2,
        (".z", true) => 3,
        (".x", false) => 0,
        (".y", false) => 1,
        (".z", false) => 2,
        _ => return None,
    };
    Some(Some(k))
}

pub fn bone_prop(chan: Option<&Chan>, b: usize, rest: &str, index: i64) -> Option<Prop> {
    let r = rest.strip_prefix('.').unwrap_or(rest);
    if let Some((name, tail)) = quoted(r) {
        return tail.is_empty().then(|| Prop::Custom(b, name.to_string()));
    }
    let idx = |tail: &str, four: bool| -> Option<u8> { component(tail, four)?.or(u8::try_from(index).ok()) };
    for (word, four) in [("location", false), ("rotation_euler", false), ("rotation_quaternion", true), ("rotation_axis_angle", true), ("scale", false)] {
        if let Some(tail) = r.strip_prefix(word) {
            if tail.is_empty() || tail.starts_with('[') || tail.starts_with('.') {
                let i = idx(tail, four)?;
                if i >= if four { 4 } else { 3 } {
                    return None;
                }
                return Some(match word {
                    "location" => Prop::Loc(b, i),
                    "rotation_euler" => Prop::Eul(b, i),
                    "rotation_quaternion" => Prop::Quat(b, i),
                    "rotation_axis_angle" => Prop::AxisAngle(b, i),
                    _ => Prop::Scale(b, i),
                });
            }
        }
    }
    if let Some(tail) = r.strip_prefix("constraints") {
        let (cname, tail) = quoted(tail)?;
        let k = chan?.cons.iter().position(|c| c.name == cname)?;
        return Some(match tail {
            ".influence" => Prop::ConInfluence(b, k),
            ".mute" => Prop::ConMute(b, k),
            ".enabled" => Prop::ConEnabled(b, k),
            ".pole_angle" => Prop::ConPole(b, k),
            ".head_tail" => Prop::ConHeadTail(b, k),
            t => match t.strip_prefix(".targets[").and_then(|x| x.strip_suffix("].weight")).and_then(|n| n.parse::<usize>().ok()) {
                Some(n) => Prop::ConWeight(b, k, n),
                None => Prop::Other,
            },
        });
    }
    let axis = |s: &str| match s {
        "x" => Some(0u8),
        "y" => Some(1),
        "z" => Some(2),
        _ => None,
    };
    if let Some(a) = r.strip_prefix("lock_ik_").and_then(axis) {
        return Some(Prop::IkLock(b, a));
    }
    if let Some(a) = r.strip_prefix("ik_stiffness_").and_then(axis) {
        return Some(Prop::IkStiff(b, a));
    }
    if r == "ik_stretch" {
        return Some(Prop::IkStretch(b));
    }
    if let Some(t) = r.strip_prefix("bbone_") {
        if let Some(k) = ["easein", "easeout", "rollin", "rollout", "curveinx", "curveinz", "curveoutx", "curveoutz"].iter().position(|w| *w == t) {
            return Some(Prop::Bend(b, k as u8));
        }
        for (word, base) in [("scalein", 8u8), ("scaleout", 11)] {
            if let Some(tail) = t.strip_prefix(word).filter(|x| x.is_empty() || x.starts_with('[') || x.starts_with('.')) {
                return idx(tail, false).filter(|i| *i < 3).map(|i| Prop::Bend(b, base + i));
            }
        }
    }
    Some(Prop::Other)
}

pub fn parse(bones: &[BBone], chans: &[Option<Chan>], path: &str, index: i64) -> Option<Prop> {
    let (name, rest) = split_bone_path(path)?;
    let b = bones.iter().position(|x| x.name == name)?;
    bone_prop(chans[b].as_ref(), b, rest, index)
}

pub struct DTar {
    pub ob: u64,
    pub prop: Option<Prop>,
    pub bone: Option<usize>,
    pub chan: i64,
    pub rot_mode: i64,
    pub flag: i64,
}

pub struct DVar {
    pub name: String,
    pub ty: i64,
    pub tars: Vec<DTar>,
}

pub struct Driver {
    pub prop: Prop,
    pub ty: i64,
    pub expr: Option<Ex>,
    pub vars: Vec<DVar>,
    pub curve: Curve,
    pub lag: bool,
}

#[derive(Default)]
pub struct DriverSet {
    pub list: Vec<Driver>,
    pub by_prop: HashMap<Prop, usize>,
    pub chan: Vec<Vec<usize>>,
    pub con: Vec<bool>,
    pub ik: Vec<bool>,
    pub python: usize,
    pub python_bones: Vec<bool>,
    pub python_bend: Vec<bool>,
}

pub fn body(b: &Blend, d: &View, ob_addr: u64, bones: &[BBone], chans: &[Option<Chan>]) -> Result<(i64, Vec<DVar>, Option<Ex>, bool), ApiError> {
    let tar_size = b.dna.find("DriverTarget").map_or(0, |s| b.dna.structs[s].size);
    let ty = d.int("type")?;
    let mut vars = Vec::new();
    for v in d.list("variables", "DriverVar", 4096)? {
        let first = v.sub("targets")?;
        let nt = v.int("num_targets")?.clamp(0, 8) as usize;
        let mut tars = Vec::new();
        for k in 0..nt {
            let t = View { b, st: first.st, at: first.at + k * tar_size };
            let tob = t.ptr("id")?;
            let path = t.cstr("rna_path")?.unwrap_or_default();
            let bone_name = t.text("pchan_name")?;
            tars.push(DTar {
                ob: tob,
                prop: if tob == ob_addr { parse(bones, chans, &path, -1) } else { None },
                bone: bones.iter().position(|x| x.name == bone_name),
                chan: t.int("transChan")?,
                rot_mode: if t.has("rotation_mode") { t.int("rotation_mode")? } else { 0 },
                flag: t.int("flag")?,
            });
        }
        vars.push(DVar { name: v.text("name")?, ty: v.int("type")?, tars });
    }
    let (mut expr, mut python) = (None, false);
    if ty == 1 {
        let names: Vec<&str> = std::iter::once("frame").chain(vars.iter().map(|v| v.name.as_str())).collect();
        expr = crate::blend_expr::parse(&d.text("expression")?, &names);
        python = expr.is_none();
    }
    Ok((ty, vars, expr, python))
}

pub fn read(b: &Blend, ob: &View, ob_addr: u64, bones: &[BBone], chans: &[Option<Chan>]) -> Result<DriverSet, ApiError> {
    let n = bones.len();
    let mut set = DriverSet { chan: vec![Vec::new(); n], con: vec![false; n], ik: vec![false; n], python_bones: vec![false; n], python_bend: vec![false; n], ..DriverSet::default() };
    let Some(adt) = (if ob.has("adt") { ob.deref("adt", "AnimData")? } else { None }) else { return Ok(set) };
    for f in adt.list("drivers", "FCurve", 1_000_000)? {
        let Some(d) = f.deref("driver", "ChannelDriver")? else { continue };
        let curve = crate::blend_anim::curve(&f, 0)?;
        if curve.muted || d.int("flag")? & 1 != 0 {
            continue;
        }
        let Some(prop) = parse(bones, chans, &curve.path, curve.index).filter(|p| *p != Prop::Other) else { continue };
        let (ty, vars, expr, python) = body(b, &d, ob_addr, bones, chans)?;
        if python {
            set.python += 1;
            if let Some(bn) = prop.bone() {
                if matches!(prop, Prop::Bend(..)) { set.python_bend[bn] = true } else { set.python_bones[bn] = true }
            }
            continue;
        }
        let id = set.list.len();
        if let Some(bn) = prop.bone() {
            if prop.is_chan() {
                set.chan[bn].push(id);
            } else if prop.is_con() {
                set.con[bn] = true;
            } else if matches!(prop, Prop::IkLock(..) | Prop::IkStiff(..) | Prop::IkStretch(..)) {
                set.ik[bn] = true;
            }
        }
        let lag = matches!(prop, Prop::Bend(b, _) if vars.iter().any(|v| v.ty == 0 && v.tars.first().is_some_and(|t| matches!(t.prop, Some(Prop::Bend(b2, _)) if b2 == b))));
        set.by_prop.insert(prop.clone(), id);
        set.list.push(Driver { prop, ty, expr, vars, curve, lag });
    }
    Ok(set)
}
