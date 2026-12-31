use crate::blend_bbone::{self as bb, Handle, SHAPE0};
use crate::blend_m4::size;
use crate::blend_mesh::{self as bm, M4};
use crate::blend_rig::{Arm, BBone};

pub struct Seg {
    pub bone: usize,
    pub n: usize,
    pub first: usize,
}

fn handle(a: &Arm, h: usize, pose: &M4, scale: Option<[f32; 3]>, roll2: f32) -> Handle {
    let y = &a.bones[h];
    Handle { pose: *pose, head: y.head, length: y.length, segments: y.segments, local_scale: scale.unwrap_or([1.0; 3]), roll2 }
}

pub fn rest_mats(a: &Arm, j: usize) -> Vec<M4> {
    let (prev, next) = bb::handles(&a.bones, j);
    let h = |k: Option<usize>| k.map(|k| handle(a, k, &a.bones[k].arm, None, a.bones[k].bend.rest[3]));
    bb::pose_mats(&a.bones[j], &a.bones[j].arm, &SHAPE0, h(prev).as_ref(), h(next).as_ref())
}

pub fn plan(a: &Arm) -> (Vec<BBone>, Vec<Seg>) {
    let (mut extra, mut segs) = (Vec::new(), Vec::new());
    for (j, x) in a.bones.iter().enumerate().filter(|(_, x)| x.deform() && x.segments > 1) {
        let rest = rest_mats(a, j);
        segs.push(Seg { bone: j, n: rest.len() - 1, first: a.bones.len() + extra.len() });
        for (s, r) in rest.iter().enumerate() {
            let arm = bm::mul(&x.arm, r);
            let mut p = x.clone();
            (p.name, p.parent, p.arm, p.segments, p.addr) = (format!("{}#{s}", x.name), j as i32, arm, 1, 0);
            (p.head, p.tail, p.length) = ([arm[3][0], arm[3][1], arm[3][2]], [arm[3][0] + arm[1][0] * 0.01, arm[3][1] + arm[1][1] * 0.01, arm[3][2] + arm[1][2] * 0.01], 0.01);
            (p.flag, p.inherit_scale) = (x.flag & !crate::blend_rig::BONE_CONNECTED, 0);
            extra.push(p);
        }
    }
    (extra, segs)
}

pub fn extra_static(a: &Arm, segs: &[Seg], poses: &[M4]) -> Vec<M4> {
    let mut out = Vec::new();
    for s in segs {
        let (j, x) = (s.bone, &a.bones[s.bone]);
        let (prev, next) = bb::handles(&a.bones, j);
        let h = |k: Option<usize>, flag: i64| {
            k.map(|k| {
                let y = &a.bones[k];
                let scale = (flag & 15 != 0).then(|| {
                    let par = (y.parent >= 0).then(|| (&a.bones[y.parent as usize].arm, &poses[y.parent as usize]));
                    size(&crate::blend_bpt::bpt(y, par).invert().apply(&poses[k]))
                });
                handle(a, k, &poses[k], scale, y.bend.rest[3] + a.chans[k].as_ref().map_or(0.0, |c| c.bend[3]))
            })
        };
        let now = a.chans[j].as_ref().map_or(SHAPE0, |c| c.bend);
        let mats = bb::pose_mats(x, &poses[j], &now, h(prev, x.bend.prev_flag).as_ref(), h(next, x.bend.next_flag).as_ref());
        out.extend(mats.iter().map(|m| bm::mul(&poses[j], m)));
    }
    out
}

pub fn split(x: &BBone, n: usize, co: [f32; 3]) -> (usize, f32) {
    let inv = crate::blend_m4::inv(&x.arm);
    let y = inv[0][1] * co[0] + inv[1][1] * co[1] + inv[2][1] * co[2] + inv[3][1];
    let pre = (y / x.length).clamp(0.0, 1.0) * n as f32;
    let index = (pre.floor() as i64).clamp(0, n as i64 - 1) as usize;
    (index, (pre - index as f32).clamp(0.0, 1.0))
}
