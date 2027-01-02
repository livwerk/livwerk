use crate::blend::{Blend, View};
use crate::blend_mesh::M4;
use crate::cmd_blend::id_name;
use engine_api::ApiError;

pub const BONE_CONNECTED: i64 = 1 << 4;
pub const BONE_HINGE: i64 = 1 << 9;
pub const BONE_NO_DEFORM: i64 = 1 << 12;
pub const BONE_NO_LOCAL_LOCATION: i64 = 1 << 22;
const CON_SPLINE_IK: i64 = crate::blend_con::SPLINE_IK;

fn bad(e: impl Into<String>) -> ApiError {
    ApiError::new("bad_file", e)
}

pub fn m4(a: &[f32]) -> M4 {
    [[a[0], a[1], a[2], a[3]], [a[4], a[5], a[6], a[7]], [a[8], a[9], a[10], a[11]], [a[12], a[13], a[14], a[15]]]
}

#[derive(Clone)]
pub struct BBone {
    pub name: String,
    pub parent: i32,
    pub arm: M4,
    pub tail: [f32; 3],
    pub flag: i64,
    pub inherit_scale: i64,
    pub segments: i64,
    pub length: f32,
    pub head: [f32; 3],
    pub bone_mat: [[f32; 3]; 3],
    pub addr: u64,
    pub bend: crate::blend_bbone::Bend,
}

impl BBone {
    pub fn deform(&self) -> bool {
        self.flag & BONE_NO_DEFORM == 0
    }
    pub fn connected(&self) -> bool {
        self.flag & BONE_CONNECTED != 0 && self.parent >= 0
    }
}

pub struct Chan {
    pub loc: [f32; 3],
    pub size: [f32; 3],
    pub eul: [f32; 3],
    pub quat: [f32; 4],
    pub axis: [f32; 3],
    pub angle: f32,
    pub rotmode: i64,
    pub pose: M4,
    pub cons: Vec<crate::blend_con::Con>,
    pub spline_len: i64,
    pub ik_flag: i64,
    pub ik_min: [f32; 3],
    pub ik_max: [f32; 3],
    pub ik_stiff: [f32; 3],
    pub ik_stretch: f32,
    pub props: Vec<(String, f32)>,
    pub bend: crate::blend_bbone::Shape,
}

pub struct Arm {
    pub ob: u64,
    pub ob_name: String,
    pub data_name: String,
    pub world: Option<M4>,
    pub bones: Vec<BBone>,
    pub chans: Vec<Option<Chan>>,
    pub action: Option<(u64, i64)>,
    pub drivers: usize,
    pub driven: Vec<bool>,
    pub nla: usize,
    pub chan_order: Vec<usize>,
    pub drv: crate::blend_drv::DriverSet,
}

fn v3(a: &[f32]) -> [f32; 3] {
    [a[0], a[1], a[2]]
}

fn walk(v: &View, parent: i32, out: &mut Vec<BBone>) -> Result<(), ApiError> {
    if out.len() > 50_000 {
        return Err(bad("The armature has more than 50,000 bones (or a loop)"));
    }
    let i = out.len() as i32;
    out.push(BBone {
        name: v.text("name")?,
        parent,
        arm: m4(&v.f32n("arm_mat", 16)?),
        tail: v3(&v.f32n("arm_tail", 3)?),
        flag: v.int("flag")?,
        inherit_scale: if v.has("inherit_scale_mode") { v.int("inherit_scale_mode")? } else { 0 },
        segments: if v.has("segments") { v.int("segments")? } else { 1 },
        length: v.f32("length")?,
        head: v3(&v.f32n("arm_head", 3)?),
        bone_mat: {
            let m = v.f32n("bone_mat", 9)?;
            [[m[0], m[1], m[2]], [m[3], m[4], m[5]], [m[6], m[7], m[8]]]
        },
        addr: v.b.addr_at(v.at),
        bend: crate::blend_bbone::read_bone(v)?,
    });
    for c in v.list("childbase", "Bone", 50_000)? {
        walk(&c, i, out)?;
    }
    Ok(())
}

pub fn bone_path(path: &str) -> Option<(String, &str)> {
    let rest = path.strip_prefix("pose.bones[\"")?;
    let (mut name, mut esc) = (String::new(), false);
    for (i, c) in rest.char_indices() {
        if esc {
            name.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            return Some((name, rest[i + 1..].strip_prefix("].").unwrap_or("")));
        } else {
            name.push(c);
        }
    }
    None
}

pub fn is_xform(prop: &str) -> bool {
    matches!(prop, "location" | "rotation_quaternion" | "rotation_euler" | "rotation_axis_angle" | "scale")
}

fn chan(b: &Blend, pc: &View) -> Result<Chan, ApiError> {
    let cons = crate::blend_con::read(b, pc)?;
    let mut spline_len = 0;
    for c in pc.list("constraints", "bConstraint", 4096)? {
        if c.int("type")? == CON_SPLINE_IK && c.int("flag")? & (crate::blend_con::F_OFF | crate::blend_con::F_DISABLE) == 0 {
            spline_len = b.view_as(c.ptr("data")?, "bSplineIKConstraint")?.map_or(0, |d| d.int("chainlen").unwrap_or(0)).max(1);
        }
    }
    let q = pc.f32n("quat", 4)?;
    Ok(Chan {
        loc: v3(&pc.f32n("loc", 3)?),
        size: v3(&pc.f32n("size", 3)?),
        eul: v3(&pc.f32n("eul", 3)?),
        quat: [q[0], q[1], q[2], q[3]],
        axis: v3(&pc.f32n("rotAxis", 3)?),
        angle: pc.f32("rotAngle")?,
        rotmode: pc.int("rotmode")?,
        pose: m4(&pc.f32n("pose_mat", 16)?),
        cons,
        spline_len,
        ik_flag: pc.int("ikflag")?,
        ik_min: v3(&pc.f32n("limitmin", 3)?),
        ik_max: v3(&pc.f32n("limitmax", 3)?),
        ik_stiff: v3(&pc.f32n("stiffness", 3)?),
        ik_stretch: pc.f32("ikstretch")?,
        props: {
            let mut out = Vec::new();
            for field in ["prop", "system_properties"] {
                if let Some(g) = if pc.has(field) { pc.deref(field, "IDProperty")? } else { None } {
                    for (name, v) in crate::blend_idprop::props(&g, 0)? {
                        if let Some(x) = v.as_f64().or(v.as_bool().map(|t| t as u8 as f64)) {
                            out.push((name, x as f32));
                        }
                    }
                }
            }
            out
        },
        bend: crate::blend_bbone::read_shape(pc)?,
    })
}

pub fn armatures(b: &Blend) -> Result<Vec<Arm>, ApiError> {
    let mut out = Vec::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"OB\0\0") {
        let ob = b.view(k, 0)?;
        let data = ob.ptr("data")?;
        if b.block_at(data).map(|d| &d.code[..2]) != Some(b"AR") {
            continue;
        }
        let Some(ar) = b.view_as(data, "bArmature")? else { continue };
        let mut bones = Vec::new();
        for r in ar.list("bonebase", "Bone", 50_000)? {
            walk(&r, -1, &mut bones)?;
        }
        crate::blend_bbone::link(&mut bones);
        let mut chans: Vec<Option<Chan>> = (0..bones.len()).map(|_| None).collect();
        let mut chan_order = Vec::new();
        if let Some(pose) = ob.deref("pose", "bPose")? {
            let index: std::collections::HashMap<&str, usize> = bones.iter().enumerate().map(|(i, x)| (x.name.as_str(), i)).collect();
            for pc in pose.list("chanbase", "bPoseChannel", 50_000)? {
                if let Some(i) = index.get(pc.text("name")?.as_str()) {
                    chans[*i] = Some(chan(b, &pc)?);
                    chan_order.push(*i);
                }
            }
        }
        let (mut action, mut drivers, mut nla, mut driven) = (None, 0usize, 0usize, vec![false; bones.len()]);
        for (owner, on_object) in [(ob, true), (ar, false)] {
            let Some(adt) = (if owner.has("adt") { owner.deref("adt", "AnimData")? } else { None }) else { continue };
            if on_object {
                let a = adt.ptr("action")?;
                if a != 0 {
                    action = Some((a, if adt.has("slot_handle") { adt.int("slot_handle")? } else { 0 }));
                }
                nla = adt.list("nla_tracks", "NlaTrack", 10_000).map_or(0, |l| l.len());
            }
            for f in adt.list("drivers", "FCurve", 1_000_000)? {
                drivers += 1;
                if let Some((name, prop)) = f.cstr("rna_path")?.as_deref().and_then(bone_path) {
                    if let (true, Some(i)) = (on_object && is_xform(prop), bones.iter().position(|x| x.name == name)) {
                        driven[i] = true;
                    }
                }
            }
        }
        let drv = crate::blend_drv::read(b, &ob, k.old, &bones, &chans)?;
        out.push(Arm { ob: k.old, ob_name: id_name(&ob)?, data_name: id_name(&ar)?, world: crate::blend_mesh::world(&ob).ok(), bones, chans, action, drivers, driven, nla, chan_order, drv });
    }
    Ok(out)
}

impl Arm {
    pub fn solved(&self) -> Vec<bool> {
        let mut s = self.driven.clone();
        for (i, c) in self.chans.iter().enumerate() {
            let Some(c) = c else { continue };
            let mut up = |mut left: i64| {
                let mut k = self.bones[i].parent;
                left = if left <= 0 { i64::MAX } else { left - 1 };
                while k >= 0 && left > 0 {
                    s[k as usize] = true;
                    k = self.bones[k as usize].parent;
                    left -= 1;
                }
            };
            if c.spline_len > 0 {
                up(c.spline_len);
            }
            for con in c.cons.iter().filter(|x| x.on()) {
                if let crate::blend_con::Data::Ik(d) = &con.data {
                    up(d.rootbone);
                }
            }
            if c.spline_len > 0 || c.cons.iter().any(|x| x.on()) {
                s[i] = true;
            }
        }
        s
    }

    pub fn fk_ok(&self) -> Vec<bool> {
        let s = self.solved();
        let mut ok = vec![true; self.bones.len()];
        for (i, x) in self.bones.iter().enumerate() {
            ok[i] = !s[i] && (x.parent < 0 || ok[x.parent as usize]);
        }
        ok
    }
}

pub fn con_name(ty: i64) -> &'static str {
    match ty {
        1 => "Child Of", 2 => "Track To", 3 => "IK", 4 => "Follow Path", 5 => "Limit Rotation", 6 => "Limit Location", 7 => "Limit Scale", 8 => "Copy Rotation",
        9 => "Copy Location", 10 => "Copy Scale", 12 => "Action", 13 => "Locked Track", 14 => "Limit Distance", 15 => "Stretch To", 16 => "Floor", 18 => "Clamp To",
        19 => "Transformation", 20 => "Shrinkwrap", 21 => "Damped Track", 22 => "Spline IK", 23 => "Copy Transforms", 24 => "Maintain Volume", 25 => "Pivot", 30 => "Armature",
        _ => "other",
    }
}
