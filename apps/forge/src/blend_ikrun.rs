use crate::blend_con::Data;
use crate::blend_ikm as km;
use crate::blend_iksolve::Ik;
use crate::blend_iktree::Tree;
use crate::blend_m4::{self as mm, M3, ID3, inv3, m3, m4, mul3, mul3v, normalize3, size, transpose3};
use crate::blend_mesh::{self as bm, ID4, M4};
use crate::blend_rot as rot;
use crate::blend_solve::Solver;
use engine_core_mesh::v::*;

fn to_k(m: &M3) -> km::M {
    [0, 1, 2].map(|r| [0, 1, 2].map(|c| m[c][r] as f64))
}

fn from_k(m: &km::M) -> M3 {
    [0, 1, 2].map(|c| [0, 1, 2].map(|r| m[r][c] as f32))
}

fn tail(pose: &M4, length: f32) -> V3 {
    [0, 1, 2].map(|r| pose[3][r] + pose[1][r] * length)
}

fn set_len(m: &mut M4, c: usize, l: f32) {
    let mut v = mm::col(m, c);
    mm::normalize_v(&mut v);
    mm::set_col(m, c, mul(v, l));
}

fn blend_from_id(src: &M3, w: f32) -> M3 {
    let (_, r, s) = mm::to_loc_rot_size(&m4(src));
    let q = rot::interp_quat([1.0, 0.0, 0.0, 0.0], rot::mat3n_to_quat(&r), w);
    let mut out = m4(&rot::quat_to_mat3(q));
    mm::rescale(&mut out, [1.0 + (s[0] - 1.0) * w, 1.0 + (s[1] - 1.0) * w, 1.0 + (s[2] - 1.0) * w]);
    m3(&out)
}

pub fn execute(s: &mut Solver, tr: &Tree) -> bool {
    let a = s.a;
    let n = tr.chans.len();
    if n == 0 {
        return true;
    }
    let mut ik = Ik::default();
    let mut seg = vec![0usize; n];
    let mut stretchy = vec![false; n];
    for (k, &b) in tr.chans.iter().enumerate() {
        let (x, c) = (&a.bones[b], a.chans[b].as_ref());
        let (ikflag, stiff, stretch) = s.ik_now(b);
        let mut flag = 0i64;
        for ax in 0..3 {
            if ikflag & (1 << ax) == 0 && ikflag & (1 << (10 + ax)) == 0 {
                flag |= 1 << ax;
            }
        }
        stretchy[k] = tr.stretch && stretch > 0.0;
        if stretchy[k] {
            flag |= 16;
        }
        seg[k] = ik.create(flag);
        ik.set_parent(seg[k], (k > 0).then(|| seg[tr.parent[k].max(0) as usize]));
        let mut bonemat = m3(&s.pose[b]);
        let mut parmat = if x.parent >= 0 { m3(&s.pose[x.parent as usize]) } else { ID3 };
        let mut start = [0f32; 3];
        if x.parent >= 0 && k > 0 {
            let p = x.parent as usize;
            start = sub([s.pose[b][3][0], s.pose[b][3][1], s.pose[b][3][2]], tail(&s.pose[p], a.bones[p].length));
        }
        let length = x.length * len(bonemat[1]);
        normalize3(&mut bonemat);
        normalize3(&mut parmat);
        let ipar = inv3(&parmat).unwrap_or(ID3);
        let basis = mul3(&transpose3(&x.bone_mat), &mul3(&ipar, &bonemat));
        let start = mul3v(&ipar, start);
        ik.set_transform(seg[k], start.map(|v| v as f64), &to_k(&x.bone_mat), &to_k(&basis), length as f64);
        if let Some(c) = c {
            for ax in 0..3 {
                if ikflag & (1 << (3 + ax)) != 0 {
                    ik.set_limit(seg[k], ax, c.ik_min[ax], c.ik_max[ax]);
                }
            }
            for ax in 0..3 {
                ik.set_stiffness(seg[k], ax, stiff[ax]);
            }
            if stretchy[k] {
                ik.set_stiffness(seg[k], 4, 1.0 - stretch * stretch);
                ik.set_limit(seg[k], 4, 0.001, 1e10);
            }
        }
    }
    let root = tr.chans[0];
    let mut rootmat = ID4;
    if a.bones[root].parent >= 0 {
        rootmat = s.pose[a.bones[root].parent as usize];
        mm::normalize_m4(&mut rootmat);
    }
    rootmat[3] = s.pose[root][3];
    let goalinv = mm::inv(&bm::mul(&s.world, &rootmat));
    let (mut blend, mut inf) = (false, 0f32);
    for g in &tr.targets {
        let con = s.con_now(g.bone, g.con);
        let Data::Ik(d) = &con.data else { continue };
        let goal = bm::mul(&goalinv, &s.ik_target(g.bone, &con, 0).unwrap_or(ID4));
        let mut goalpos = [goal[3][0], goal[3][1], goal[3][2]];
        let mut goalrot = m3(&goal);
        normalize3(&mut goalrot);
        let off = con.flag & crate::blend_con::F_OFF != 0;
        let mut pole = None;
        if d.pole.ob != 0 {
            let pm = s.ik_target(g.bone, &con, 1).unwrap_or(ID4);
            if d.flag & (1 << 6) != 0 {
                break;
            }
            let p = bm::mul(&goalinv, &pm);
            pole = Some([p[3][0], p[3][1], p[3][2]]);
            blend = true;
            inf = if off { 0.0 } else { con.enforce };
        }
        if !blend && (off || con.enforce != 1.0) {
            let fac = if off { 0.0 } else { con.enforce };
            let mfac = 1.0 - fac;
            let tipb = tr.chans[g.tip];
            let mut end = s.pose[tipb];
            let t = tail(&s.pose[tipb], a.bones[tipb].length);
            end[3] = [t[0], t[1], t[2], 1.0];
            let wp = mm::mul3x(&goalinv, &s.world, &end);
            for r in 0..3 {
                goalpos[r] = fac * goalpos[r] + mfac * wp[3][r];
            }
            let q = rot::interp_quat(rot::mat3_to_quat(&goalrot), rot::mat4_to_quat(&wp), mfac);
            goalrot = rot::quat_to_mat3(q);
        }
        let tip = seg[g.tip];
        if d.flag & (1 << 5) != 0 && d.weight != 0.0 {
            if let Some(p) = pole {
                ik.set_pole(tip, goalpos.map(|v| v as f64), p.map(|v| v as f64), d.pole_angle, d.flag & (1 << 7) != 0);
            }
            ik.add_goal(tip, goalpos.map(|v| v as f64), d.weight);
        }
        if d.flag & (1 << 1) != 0 && d.orient_weight != 0.0 && d.flag & (1 << 2) == 0 {
            ik.add_goal_orientation(tip, to_k(&goalrot), d.orient_weight);
        }
    }
    ik.solve(seg[0], tr.iterations);
    let has_stretch = stretchy.iter().any(|x| *x);
    let mut change: Vec<M3> = Vec::with_capacity(n);
    let mut st = vec![1f32; n];
    for (k, &b) in tr.chans.iter().enumerate() {
        let mut bc = from_k(&ik.segs[seg[k]].basis_change());
        if has_stretch {
            let parent = if tr.parent[k] >= 0 { st[tr.parent[k] as usize] } else { 1.0 };
            if stretchy[k] {
                let c = ik.segs[seg[k]].composite.unwrap_or(seg[k]);
                let dy = (ik.segs[c].trans[1] - ik.segs[c].orig_trans[1]) as f32;
                let length = a.bones[b].length * len(mm::col(&s.pose[b], 1));
                st[k] = if length == 0.0 { 1.0 } else { (dy + length) / length };
            }
            let k2 = if parent == 0.0 { 1.0 } else { st[k] / parent };
            bc = bc.map(|c| c.map(|v| v * k2));
        }
        if blend && inf != 1.0 {
            bc = blend_from_id(&bc, inf);
        }
        change.push(bc);
    }
    let delta: Vec<M4> = tr.chans.iter().map(|&b| if a.bones[b].parent >= 0 { bm::mul(&mm::inv(&s.pose[a.bones[b].parent as usize]), &s.pose[b]) } else { s.pose[b] }).collect();
    for (k, &b) in tr.chans.iter().enumerate() {
        let mut pose = if a.bones[b].parent >= 0 { bm::mul(&s.pose[a.bones[b].parent as usize], &delta[k]) } else { delta[k] };
        let sc = size(&pose);
        set_len(&mut pose, 0, sc[1]);
        set_len(&mut pose, 2, sc[1]);
        pose = bm::mul(&pose, &m4(&change[k]));
        let iks = [len(change[k][0]), len(change[k][1]), len(change[k][2])];
        set_len(&mut pose, 0, sc[0] * iks[0]);
        set_len(&mut pose, 2, sc[2] * iks[2]);
        s.pose[b] = pose;
    }
    true
}
