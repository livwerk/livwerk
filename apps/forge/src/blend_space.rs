use crate::blend_bpt::Bpt;
use crate::blend_m4::{inv, mul3x, normalize_m4};
use crate::blend_mesh::{self as bm, M4};

pub const WORLD: i64 = 0;
pub const LOCAL: i64 = 1;
pub const POSE: i64 = 2;
pub const PARLOCAL: i64 = 3;
pub const CUSTOM: i64 = 5;
pub const OWNLOCAL: i64 = 6;

pub struct BoneSpace<'a> {
    pub world: &'a M4,
    pub bpt: &'a Bpt,
    pub arm: &'a M4,
}

pub struct OwnerSpace<'a> {
    pub arm: Option<&'a M4>,
    pub custom: &'a M4,
}

fn own_diff(sp: &BoneSpace, own: &OwnerSpace) -> M4 {
    let mut d = match own.arm {
        Some(oa) => bm::mul(&inv(oa), sp.arm),
        None => *sp.arm,
    };
    d[3] = [0.0, 0.0, 0.0, 1.0];
    d
}

pub fn convert(mat: &M4, from: i64, to: i64, sp: &BoneSpace, own: &OwnerSpace) -> M4 {
    if from == to {
        return *mat;
    }
    match from {
        WORLD => {
            if to == CUSTOM {
                return bm::mul(&inv(own.custom), mat);
            }
            let m = bm::mul(&inv(sp.world), mat);
            if matches!(to, LOCAL | PARLOCAL | OWNLOCAL) { convert(&m, POSE, to, sp, own) } else { m }
        }
        POSE => match to {
            LOCAL => sp.bpt.invert().apply(mat),
            OWNLOCAL => convert(&sp.bpt.invert().apply(mat), LOCAL, to, sp, own),
            PARLOCAL => bm::mul(&inv(sp.arm), mat),
            _ => {
                let m = bm::mul(sp.world, mat);
                if to != WORLD { convert(&m, WORLD, to, sp, own) } else { m }
            }
        },
        LOCAL => {
            if to == OWNLOCAL {
                let d = own_diff(sp, own);
                return mul3x(&d, mat, &inv(&d));
            }
            let m = sp.bpt.apply(mat);
            if matches!(to, WORLD | PARLOCAL | CUSTOM) { convert(&m, POSE, to, sp, own) } else { m }
        }
        OWNLOCAL => {
            let d = own_diff(sp, own);
            let m = mul3x(&inv(&d), mat, &d);
            if to != LOCAL { convert(&m, LOCAL, to, sp, own) } else { m }
        }
        PARLOCAL => {
            let m = bm::mul(sp.arm, mat);
            if matches!(to, WORLD | LOCAL | OWNLOCAL | CUSTOM) { convert(&m, POSE, to, sp, own) } else { m }
        }
        CUSTOM => {
            let m = bm::mul(own.custom, mat);
            if to != WORLD { convert(&m, WORLD, to, sp, own) } else { m }
        }
        _ => *mat,
    }
}

pub struct ObjSpace {
    pub parent: Option<M4>,
    pub own: M4,
}

pub fn convert_obj(mat: &M4, to: i64, sp: &ObjSpace, custom: &M4) -> M4 {
    match to {
        LOCAL => {
            let diff = match &sp.parent {
                Some(p) => *p,
                None => {
                    let mut d = sp.own;
                    normalize_m4(&mut d);
                    d[3] = [0.0, 0.0, 0.0, 1.0];
                    d
                }
            };
            bm::mul(&inv(&diff), mat)
        }
        CUSTOM => bm::mul(&inv(custom), mat),
        _ => *mat,
    }
}

pub struct BoneNow<'a> {
    pub sp: BoneSpace<'a>,
    pub pose: &'a M4,
    pub length: f32,
}

pub fn bone_target(t: &BoneNow, headtail: f32, to: i64, own: &OwnerSpace) -> M4 {
    let mut m = *t.pose;
    if headtail >= 0.000001 {
        for r in 0..3 {
            let (head, tail) = (t.pose[3][r], t.pose[3][r] + t.pose[1][r] * t.length);
            m[3][r] = head + (tail - head) * headtail;
        }
    }
    convert(&bm::mul(t.sp.world, &m), WORLD, to, &t.sp, own)
}
