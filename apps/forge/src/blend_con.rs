use crate::blend::{Blend, View};
use crate::blend_mesh::M4;
use crate::blend_rig::m4;
use engine_api::ApiError;

pub const CHILD_OF: i64 = 1;
pub const TRACK_TO: i64 = 2;
pub const IK: i64 = 3;
pub const FOLLOW_PATH: i64 = 4;
pub const ROT_LIMIT: i64 = 5;
pub const LOC_LIMIT: i64 = 6;
pub const SIZE_LIMIT: i64 = 7;
pub const ROT_LIKE: i64 = 8;
pub const LOC_LIKE: i64 = 9;
pub const SIZE_LIKE: i64 = 10;
pub const ACTION: i64 = 12;
pub const LOCK_TRACK: i64 = 13;
pub const DIST_LIMIT: i64 = 14;
pub const STRETCH_TO: i64 = 15;
pub const MIN_MAX: i64 = 16;
pub const CLAMP_TO: i64 = 18;
pub const TRANSFORM: i64 = 19;
pub const DAMP_TRACK: i64 = 21;
pub const SPLINE_IK: i64 = 22;
pub const TRANS_LIKE: i64 = 23;
pub const SAME_VOL: i64 = 24;
pub const PIVOT: i64 = 25;
pub const ARMATURE: i64 = 30;

pub const F_DISABLE: i64 = 1 << 2;
pub const F_OFF: i64 = 1 << 9;
pub const F_BBONE_SHAPE: i64 = 1 << 10;
pub const F_BBONE_FULL: i64 = 1 << 12;

#[derive(Clone, Default)]
pub struct Tar {
    pub ob: u64,
    pub sub: String,
    pub weight: f32,
}

#[derive(Clone, Default)]
pub struct IkData {
    pub flag: i64,
    pub rootbone: i64,
    pub iterations: i64,
    pub pole: Tar,
    pub pole_angle: f32,
    pub weight: f32,
    pub orient_weight: f32,
    pub grab: [f32; 3],
}

#[derive(Clone)]
pub enum Data {
    ChildOf { flag: i64, inv: M4 },
    TrackTo { axis: i64, up: i64, flags: i64 },
    Ik(IkData),
    LocLimit { lim: [f32; 6], flag: i64 },
    RotLimit { lim: [f32; 6], flag: i64, order: i64, legacy: bool },
    SizeLimit { lim: [f32; 6], flag: i64 },
    LocLike { flag: i64 },
    RotLike { flag: i64, order: i64, mix: i64 },
    SizeLike { flag: i64, power: f32 },
    TransLike { flag: i64, mix: i64 },
    SameVol { axis: i64, mode: i64, volume: f32 },
    Armature { flag: i64 },
    LockTrack { track: i64, lock: i64 },
    DistLimit { dist: f32, soft: f32, flag: i64, mode: i64 },
    StretchTo { flag: i64, volmode: i64, plane: i64, orglength: f32, bulge: f32, bmin: f32, bmax: f32, bsmooth: f32 },
    MinMax { which: i64, offset: f32, flag: i64 },
    Transform(Box<Xform>),
    DampTrack { track: i64 },
    Pivot { offset: [f32; 3], axis: i64, flag: i64 },
    Action { kind: i64, start: f32, end: f32, min: f32, max: f32, flag: i64, mix: i64, eval_time: f32, act: u64, slot: i64 },
    FollowPath { flag: i64, offset: f32, offset_fac: f32 },
    ClampTo { axis: i64, cyclic: bool },
    SplineIk { chainlen: i64, flag: i64, xz: i64, y: i64, bulge: [f32; 4], points: Vec<f32> },
    Other,
}

#[derive(Clone, Default)]
pub struct Xform {
    pub from: i64,
    pub to: i64,
    pub map: [usize; 3],
    pub expo: bool,
    pub from_rot_mode: i64,
    pub to_order: i64,
    pub mix_loc: i64,
    pub mix_rot: i64,
    pub mix_scale: i64,
    pub ranges: [[[f32; 3]; 4]; 3],
}

#[derive(Clone)]
pub struct Con {
    pub ty: i64,
    pub name: String,
    pub flag: i64,
    pub own_space: i64,
    pub tar_space: i64,
    pub enforce: f32,
    pub headtail: f32,
    pub space: Tar,
    pub tars: Vec<Tar>,
    pub data: Data,
}

impl Con {
    pub fn on(&self) -> bool {
        if self.flag & F_OFF != 0 || self.enforce == 0.0 {
            return false;
        }
        if self.flag & F_DISABLE != 0 {
            return matches!(&self.data, Data::Ik(d) if d.flag & ((1 << 2) | (1 << 3)) != 0);
        }
        true
    }
    pub fn is_ik(&self) -> bool {
        self.ty == IK
    }
}

fn v3(d: &View, name: &str) -> Result<[f32; 3], ApiError> {
    let v = d.f32n(name, 3)?;
    Ok([v[0], v[1], v[2]])
}

fn int_or(d: &View, name: &str, default: i64) -> i64 {
    if d.has(name) { d.int(name).unwrap_or(default) } else { default }
}

fn f_or(d: &View, name: &str, default: f32) -> f32 {
    if d.has(name) { d.f32(name).unwrap_or(default) } else { default }
}

fn tar(d: &View) -> Result<Tar, ApiError> {
    Ok(Tar { ob: d.ptr(d.pick(&["tar", "target"]).unwrap_or("tar"))?, sub: if d.has("subtarget") { d.text("subtarget")? } else { String::new() }, weight: 1.0 })
}

fn limits(d: &View) -> Result<[f32; 6], ApiError> {
    Ok([d.f32("xmin")?, d.f32("xmax")?, d.f32("ymin")?, d.f32("ymax")?, d.f32("zmin")?, d.f32("zmax")?])
}

pub fn read(b: &Blend, owner: &View) -> Result<Vec<Con>, ApiError> {
    let mut out = Vec::new();
    for c in owner.list("constraints", "bConstraint", 4096)? {
        let ty = c.int("type")?;
        let (data, tars) = body(b, ty, c.ptr("data")?)?.unwrap_or((Data::Other, Vec::new()));
        let space = if c.has("space_object") { Tar { ob: c.ptr("space_object")?, sub: c.text("space_subtarget")?, weight: 1.0 } } else { Tar::default() };
        out.push(Con { ty, name: c.text("name")?, flag: c.int("flag")?, own_space: c.int("ownspace")?, tar_space: c.int("tarspace")?, enforce: c.f32("enforce")?, headtail: f_or(&c, "headtail", 0.0), space, tars, data });
    }
    Ok(out)
}

type Body = Option<(Data, Vec<Tar>)>;

fn body(b: &Blend, ty: i64, dp: u64) -> Result<Body, ApiError> {
    let name = match ty {
        CHILD_OF => "bChildOfConstraint",
        TRACK_TO => "bTrackToConstraint",
        IK => "bKinematicConstraint",
        LOC_LIMIT => "bLocLimitConstraint",
        ROT_LIMIT => "bRotLimitConstraint",
        SIZE_LIMIT => "bSizeLimitConstraint",
        LOC_LIKE => "bLocateLikeConstraint",
        ROT_LIKE => "bRotateLikeConstraint",
        SIZE_LIKE => "bSizeLikeConstraint",
        TRANS_LIKE => "bTransLikeConstraint",
        SAME_VOL => "bSameVolumeConstraint",
        ARMATURE => "bArmatureConstraint",
        LOCK_TRACK => "bLockTrackConstraint",
        DIST_LIMIT => "bDistLimitConstraint",
        STRETCH_TO => "bStretchToConstraint",
        MIN_MAX => "bMinMaxConstraint",
        TRANSFORM => "bTransformConstraint",
        DAMP_TRACK => "bDampTrackConstraint",
        PIVOT => "bPivotConstraint",
        SPLINE_IK => "bSplineIKConstraint",
        ACTION => "bActionConstraint",
        FOLLOW_PATH => "bFollowPathConstraint",
        CLAMP_TO => "bClampToConstraint",
        _ => return Ok(None),
    };
    if b.dna.find(name).is_none() {
        return Ok(None);
    }
    let Some(d) = b.view_as(dp, name)? else { return Ok(None) };
    let one = |d: &View| -> Result<Vec<Tar>, ApiError> { Ok(vec![tar(d)?]) };
    Ok(Some(match ty {
        CHILD_OF => (Data::ChildOf { flag: d.int("flag")?, inv: m4(&d.f32n("invmat", 16)?) }, one(&d)?),
        TRACK_TO => (Data::TrackTo { axis: d.int("reserved1")?.clamp(0, 5), up: d.int("reserved2")?.clamp(0, 2), flags: d.int("flags")? }, one(&d)?),
        IK => {
            let pole = Tar { ob: d.ptr("poletar")?, sub: d.text("polesubtarget")?, weight: 1.0 };
            let ik = IkData { flag: d.int("flag")?, rootbone: d.int("rootbone")?, iterations: d.int("iterations")?, pole, pole_angle: d.f32("poleangle")?, weight: d.f32("weight")?, orient_weight: d.f32("orientweight")?, grab: v3(&d, "grabtarget")? };
            (Data::Ik(ik), one(&d)?)
        }
        LOC_LIMIT => (Data::LocLimit { lim: limits(&d)?, flag: d.int("flag")? }, Vec::new()),
        ROT_LIMIT => (Data::RotLimit { lim: limits(&d)?, flag: d.int("flag")?, order: int_or(&d, "euler_order", 0), legacy: b.version < 402 || d.int("flag")? & (1 << 3) != 0 }, Vec::new()),
        SIZE_LIMIT => (Data::SizeLimit { lim: limits(&d)?, flag: d.int("flag")? }, Vec::new()),
        LOC_LIKE => (Data::LocLike { flag: d.int("flag")? }, one(&d)?),
        ROT_LIKE => {
            let flag = d.int("flag")?;
            let mix = if d.has("mix_mode") { d.int("mix_mode")? } else if flag & (1 << 7) != 0 { 1 } else { 0 };
            (Data::RotLike { flag, order: int_or(&d, "euler_order", 0), mix }, one(&d)?)
        }
        SIZE_LIKE => (Data::SizeLike { flag: d.int("flag")?, power: f_or(&d, "power", 1.0) }, one(&d)?),
        TRANS_LIKE => (Data::TransLike { flag: int_or(&d, "flag", 0), mix: int_or(&d, "mix_mode", 0) }, one(&d)?),
        SAME_VOL => (Data::SameVol { axis: int_or(&d, "free_axis", int_or(&d, "flag", 0)), mode: int_or(&d, "mode", 0), volume: d.f32("volume")? }, Vec::new()),
        ARMATURE => {
            let mut tars = Vec::new();
            for t in d.list("targets", "bConstraintTarget", 4096)? {
                tars.push(Tar { ob: t.ptr("tar")?, sub: t.text("subtarget")?, weight: t.f32("weight")? });
            }
            (Data::Armature { flag: d.int("flag")? }, tars)
        }
        LOCK_TRACK => (Data::LockTrack { track: d.int("trackflag")?, lock: d.int("lockflag")? }, one(&d)?),
        SPLINE_IK => {
            let n = d.int("numpoints")?.clamp(0, 1024) as usize;
            let mut points = Vec::new();
            if let Some(blk) = b.block_at(d.ptr("points")?).filter(|k| n > 0 && k.len >= n * 4) {
                for i in 0..n {
                    points.push(b.f32_at(blk.start + i * 4)?);
                }
            }
            (
                Data::SplineIk { chainlen: d.int("chainlen")?, flag: d.int("flag")?, xz: d.int("xzScaleMode")?, y: int_or(&d, "yScaleMode", 0), bulge: [f_or(&d, "bulge", 1.0), f_or(&d, "bulge_min", 1.0), f_or(&d, "bulge_max", 1.0), f_or(&d, "bulge_smooth", 0.0)], points },
                vec![Tar { ob: d.ptr("tar")?, sub: String::new(), weight: 1.0 }],
            )
        }
        FOLLOW_PATH => (
            Data::FollowPath { flag: d.int("followflag")?, offset: d.f32("offset")?, offset_fac: f_or(&d, "offset_fac", 0.0) },
            vec![Tar { ob: d.ptr("tar")?, sub: String::new(), weight: 1.0 }],
        ),
        CLAMP_TO => (Data::ClampTo { axis: d.int("flag")?, cyclic: d.int("flag2")? & 1 != 0 }, vec![Tar { ob: d.ptr("tar")?, sub: String::new(), weight: 1.0 }]),
        ACTION => (
            Data::Action { kind: d.int("type")?, start: d.int("start")? as f32, end: d.int("end")? as f32, min: d.f32("min")?, max: d.f32("max")?, flag: int_or(&d, "flag", 0), mix: int_or(&d, "mix_mode", 0), eval_time: f_or(&d, "eval_time", 0.0), act: d.ptr("act")?, slot: int_or(&d, "action_slot_handle", 0) },
            one(&d)?,
        ),
        DIST_LIMIT => (Data::DistLimit { dist: d.f32("dist")?, soft: d.f32("soft")?, flag: d.int("flag")?, mode: d.int("mode")? }, one(&d)?),
        STRETCH_TO => (
            Data::StretchTo { flag: int_or(&d, "flag", 0), volmode: d.int("volmode")?, plane: d.int("plane")?, orglength: d.f32("orglength")?, bulge: d.f32("bulge")?, bmin: f_or(&d, "bulge_min", 1.0), bmax: f_or(&d, "bulge_max", 1.0), bsmooth: f_or(&d, "bulge_smooth", 0.0) },
            one(&d)?,
        ),
        MIN_MAX => (Data::MinMax { which: d.int("minmaxflag")?, offset: d.f32("offset")?, flag: d.int("flag")? }, one(&d)?),
        TRANSFORM => {
            let off = d.at + b.dna.structs[d.st].field("map").map_or(0, |f| f.off);
            let map = b.data.get(off..off + 3).map_or([0, 1, 2], |s| [s[0] as usize % 3, s[1] as usize % 3, s[2] as usize % 3]);
            let r = |x: [&str; 4]| -> Result<[[f32; 3]; 4], ApiError> { Ok([v3(&d, x[0])?, v3(&d, x[1])?, v3(&d, x[2])?, v3(&d, x[3])?]) };
            let loc = r(["from_min", "from_max", "to_min", "to_max"])?;
            let rot = if d.has("from_min_rot") { r(["from_min_rot", "from_max_rot", "to_min_rot", "to_max_rot"])? } else { loc };
            let sc = if d.has("from_min_scale") { r(["from_min_scale", "from_max_scale", "to_min_scale", "to_max_scale"])? } else { loc };
            let x = Xform { from: d.int("from")?, to: d.int("to")?, map, expo: d.int("expo")? != 0, from_rot_mode: int_or(&d, "from_rotation_mode", 0), to_order: int_or(&d, "to_euler_order", 0), mix_loc: int_or(&d, "mix_mode_loc", 0), mix_rot: int_or(&d, "mix_mode_rot", 0), mix_scale: int_or(&d, "mix_mode_scale", 0), ranges: [loc, rot, sc] };
            (Data::Transform(Box::new(x)), one(&d)?)
        }
        DAMP_TRACK => (Data::DampTrack { track: d.int("trackflag")? }, one(&d)?),
        PIVOT => (Data::Pivot { offset: v3(&d, "offset")?, axis: d.int("rotAxis")?, flag: d.int("flag")? }, one(&d)?),
        _ => (Data::Other, one(&d)?),
    }))
}
