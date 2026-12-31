use crate::blend_m4::{det3, inv, m3, normalize_m4, ortho_stable, rescale, size, size_fix_shear};
use crate::blend_mesh::{self as bm, ID4, M4};
use crate::blend_rig::{BBone, BONE_CONNECTED, BONE_HINGE, BONE_NO_LOCAL_LOCATION};

#[derive(Clone, Copy)]
pub struct Vals {
    pub loc: [f32; 3],
    pub quat: [f32; 4],
    pub eul: [f32; 3],
    pub axis: [f32; 3],
    pub angle: f32,
    pub size: [f32; 3],
}

pub const REST: Vals = Vals { loc: [0.0; 3], quat: [1.0, 0.0, 0.0, 0.0], eul: [0.0; 3], axis: [0.0, 1.0, 0.0], angle: 0.0, size: [1.0; 3] };

pub fn chan_mat(v: &Vals, rotmode: i64, flag: i64) -> M4 {
    let mut r = match rotmode {
        0 => if v.quat.iter().all(|x| *x == 0.0) { bm::quat(&[0.0, 1.0, 0.0, 0.0]) } else { bm::quat(&v.quat) },
        -1 => bm::axis_angle(&v.axis, v.angle),
        m => bm::euler(&v.eul, m),
    };
    rescale(&mut r, v.size);
    if flag & BONE_CONNECTED == 0 {
        r[3] = [v.loc[0], v.loc[1], v.loc[2], 1.0];
    }
    r
}

pub struct Bpt {
    pub rotscale: M4,
    pub loc: M4,
    pub post: [f32; 3],
}

pub fn bpt(x: &BBone, parent: Option<(&M4, &M4)>) -> Bpt {
    let no_local = x.flag & BONE_NO_LOCAL_LOCATION != 0;
    let Some((parm, ppose)) = parent else {
        let mut loc = x.arm;
        if no_local {
            loc = ID4;
            loc[3] = x.arm[3];
        }
        return Bpt { rotscale: x.arm, loc, post: [1.0; 3] };
    };
    let offs = bm::mul(&inv(parm), &x.arm);
    let use_rot = x.flag & BONE_HINGE == 0;
    let full = use_rot && x.inherit_scale == 0;
    let mut post = [1.0f32; 3];
    let rotscale = if full {
        bm::mul(ppose, &offs)
    } else {
        let mut t = if use_rot { *ppose } else { *parm };
        match (use_rot, x.inherit_scale) {
            (true, 2 | 3) => ortho_stable(&mut t, true),
            (true, 5) => {
                ortho_stable(&mut t, false);
                post = normalize_m4(&mut t);
            }
            (true, 4) => {
                normalize_m4(&mut t);
            }
            (false, 0) => rescale(&mut t, size(ppose)),
            (false, 1) => rescale(&mut t, size_fix_shear(ppose)),
            (false, 5) => post = size_fix_shear(ppose),
            _ => {}
        }
        if x.inherit_scale == 2 {
            let k = det3(&m3(ppose)).abs().cbrt();
            rescale(&mut t, [k; 3]);
        }
        let mut rs = bm::mul(&t, &offs);
        if x.inherit_scale == 1 {
            ortho_stable(&mut rs, false);
        }
        rs
    };
    let loc = if no_local {
        let mut l = *ppose;
        let p = bm::apply(ppose, [offs[3][0], offs[3][1], offs[3][2]]);
        l[3] = [p[0], p[1], p[2], 1.0];
        l
    } else if !full {
        bm::mul(ppose, &offs)
    } else {
        rotscale
    };
    Bpt { rotscale, loc, post }
}

impl Bpt {
    pub fn apply(&self, m: &M4) -> M4 {
        let mut out = bm::mul(&self.rotscale, m);
        let p = bm::apply(&self.loc, [m[3][0], m[3][1], m[3][2]]);
        out[3] = [p[0], p[1], p[2], 1.0];
        rescale(&mut out, self.post);
        out
    }

    pub fn invert(&self) -> Bpt {
        Bpt { rotscale: inv(&self.rotscale), loc: inv(&self.loc), post: self.post.map(|x| if x != 0.0 { 1.0 / x } else { 0.0 }) }
    }
}
