use crate::blend_con::{Con, Data, Xform};
use crate::blend_contrack as tr;
use crate::blend_m4::{self as mm, det3, loc_rot_size, m3, m4, mul3, mul3v, mul_channels, normalize3, ortho_stable, rescale, size, to_loc_rot_size};
use crate::blend_mesh::{self as bm, M4};
use crate::blend_rot as rot;
use engine_core_mesh::v::*;

#[derive(Clone, Copy)]
pub struct TarMat {
    pub m: M4,
    pub order: i64,
}

pub enum Outcome {
    Done,
    WorldOnce,
    Unsupported,
}

fn loc(m: &M4) -> V3 {
    [m[3][0], m[3][1], m[3][2]]
}

fn set_loc(m: &mut M4, p: V3) {
    m[3] = [p[0], p[1], p[2], 1.0];
}

fn loc_eul_size(l: V3, e: V3, s: V3, order: i64) -> M4 {
    let mut m = m4(&rot::eul_to_mat3(e, order));
    rescale(&mut m, s);
    set_loc(&mut m, l);
    m
}

fn clamp_lim(v: &mut V3, lim: &[f32; 6], flag: i64) {
    for i in 0..3 {
        if flag & (1 << (2 * i)) != 0 {
            v[i] = v[i].max(lim[2 * i]);
        }
        if flag & (1 << (2 * i + 1)) != 0 {
            v[i] = v[i].min(lim[2 * i + 1]);
        }
    }
}

fn wrap_angle(a: f32) -> f32 {
    let b = a as f64 * (0.5 / std::f64::consts::PI) + 0.5;
    (((b - b.floor()) - 0.5) * (2.0 * std::f64::consts::PI)) as f32
}

fn clamp_angle(a: f32, min: f32, max: f32) -> f32 {
    if (max - min) as f64 >= 2.0 * std::f64::consts::PI {
        return a;
    }
    if max <= min {
        return min;
    }
    let (lo, hi) = (wrap_angle(min - a), wrap_angle(max - a));
    if lo < hi {
        return a + 0.0f32.clamp(lo, hi);
    }
    if hi >= 0.0 || lo <= 0.0 {
        return a;
    }
    if hi.abs() < lo.abs() { a + hi } else { a + lo }
}

fn child_of(m: &mut M4, ct: &TarMat, flag: i64, inv: &M4, order: i64, ob_world: &M4) {
    let all = flag & 511 == 511;
    let (parmat, mut inverse) = if all {
        (ct.m, *inv)
    } else {
        let (mut l, mut e, mut s) = (loc(&ct.m), rot::mat4_to_eul(&ct.m, ct.order), size(&ct.m));
        let (mut lo, mut eo, mut so) = (loc(inv), rot::mat4_to_eul(inv, order), size(inv));
        for i in 0..3 {
            if flag & (1 << i) == 0 {
                (l[i], lo[i]) = (0.0, 0.0);
            }
            if flag & (1 << (3 + i)) == 0 {
                (e[i], eo[i]) = (0.0, 0.0);
            }
            if flag & (1 << (6 + i)) == 0 {
                (s[i], so[i]) = (1.0, 1.0);
            }
        }
        (loc_eul_size(l, e, s, ct.order), loc_eul_size(lo, eo, so, order))
    };
    if flag & (1 << 9) != 0 {
        inverse = bm::mul(&mm::inv(&parmat), ob_world);
    }
    let orig = *m;
    *m = mm::mul3x(&parmat, &inverse, &orig);
    for i in 0..3 {
        if flag & (1 << i) == 0 {
            m[3][i] = orig[3][i];
        }
    }
}

fn rot_like(m: &mut M4, ct: &TarMat, flag: i64, order: i64, mix: i64) {
    let (l, oldrot, s) = to_loc_rot_size(m);
    let obeul = rot::mat4_to_eul(m, order);
    let mut t = ct.m;
    ortho_stable(&mut t, true);
    let mut eul = rot::mat4_to_compatible_eul(obeul, order, &t);
    let legacy = mix == 1;
    let def = if mix == 0 || mix == 1 { obeul } else { [0.0; 3] };
    for i in 0..3 {
        if flag & (1 << i) == 0 {
            eul[i] = def[i];
        } else {
            if legacy {
                rot::rotate_eul(&mut eul, order, i, obeul[i]);
            }
            if flag & (1 << (4 + i)) != 0 {
                eul[i] *= -1.0;
            }
        }
    }
    if mix == 2 {
        eul = add(eul, obeul);
    }
    rot::compatible_eul(&mut eul, obeul);
    let mut newrot = rot::eul_to_mat3(eul, order);
    match mix {
        3 => newrot = mul3(&newrot, &oldrot),
        4 => newrot = mul3(&oldrot, &newrot),
        _ => {}
    }
    *m = loc_rot_size(l, &newrot, s);
}

fn size_like(m: &mut M4, ct: &TarMat, flag: i64, power: f32) {
    let ob = size(m);
    let mut s = if flag & 32 != 0 {
        let mut total = 1.0f32;
        if flag & 7 == 7 {
            total = det3(&m3(&ct.m)).abs();
        } else {
            let ts = size(&ct.m);
            for i in 0..3 {
                if flag & (1 << i) != 0 {
                    total *= ts[i];
                }
            }
        }
        [(total as f64).cbrt() as f32; 3]
    } else {
        size(&ct.m)
    };
    s = s.map(|x| x.powf(power));
    if flag & 8 != 0 {
        s = if flag & 16 != 0 { [s[0] * ob[0], s[1] * ob[1], s[2] * ob[2]] } else { [s[0] + ob[0] - 1.0, s[1] + ob[1] - 1.0, s[2] + ob[2] - 1.0] };
    }
    for i in 0..3 {
        if flag & ((1 << i) | 32) != 0 && ob[i] != 0.0 {
            let k = s[i] / ob[i];
            for r in 0..3 {
                m[i][r] *= k;
            }
        }
    }
}

fn transform(m: &mut M4, ct: &TarMat, d: &Xform, order: i64) {
    let mut dv = match d.from {
        2 => {
            let s = size(&ct.m);
            if mm::is_negative(&ct.m) { s.map(|x| -x) } else { s }
        }
        1 => {
            let b = rot::rot_channels(&ct.m, order, d.from_rot_mode, true);
            [b[1], b[2], b[3]]
        }
        _ => loc(&ct.m),
    };
    let fr = &d.ranges[d.from.clamp(0, 2) as usize];
    let to_order = if d.to == 1 && d.to_order != 0 { d.to_order } else { order };
    let (mut l, mut r, mut s) = to_loc_rot_size(m);
    let mut sval = [0f32; 3];
    for i in 0..3 {
        if !d.expo {
            if dv[i] < fr[0][i] {
                dv[i] = fr[0][i];
            } else if dv[i] > fr[1][i] {
                dv[i] = fr[1][i];
            }
        }
        let span = fr[1][i] - fr[0][i];
        sval[i] = if span != 0.0 { (dv[i] - fr[0][i]) / span } else { 0.0 };
    }
    let tr = &d.ranges[d.to.clamp(0, 2) as usize];
    let new: V3 = [0, 1, 2].map(|i| tr[2][i] + sval[d.map[i]] * (tr[3][i] - tr[2][i]));
    match d.to {
        2 => s = if d.mix_scale == 1 { [s[0] * new[0], s[1] * new[1], s[2] * new[2]] } else { new },
        1 => {
            r = match d.mix_rot {
                1 => rot::eul_to_mat3(new, to_order),
                2 => mul3(&rot::eul_to_mat3(new, to_order), &r),
                3 => mul3(&r, &rot::eul_to_mat3(new, to_order)),
                _ => rot::eul_to_mat3(add(new, rot::mat3_to_eul(&r, to_order)), to_order),
            }
        }
        _ => l = if d.mix_loc == 1 { new } else { add(l, new) },
    }
    *m = loc_rot_size(l, &r, s);
}

fn dist_limit(m: &mut M4, ct: &TarMat, dist0: f32, soft: f32, flag: i64, mode: i64) {
    let d = dist(loc(m), loc(&ct.m));
    let lim = if dist0 == 0.0 { d } else { dist0 };
    let (mut clamp, mut sfac) = (false, 1.0f32);
    match mode {
        1 => {
            if d <= lim {
                clamp = true;
                if d != 0.0 {
                    sfac = lim / d;
                }
            }
        }
        0 => {
            if d >= lim {
                clamp = true;
                if d != 0.0 {
                    sfac = lim / d;
                }
            } else if flag & 1 != 0 && d >= lim - soft {
                sfac = soft * (1.0 - (-(d - lim) / soft).exp()) + lim;
                if d != 0.0 {
                    sfac /= d;
                }
                clamp = true;
            }
        }
        _ => {
            if (d - lim).abs() >= f32::EPSILON {
                clamp = true;
                if d != 0.0 {
                    sfac = lim / d;
                }
            }
        }
    }
    if clamp {
        let (a, b) = (loc(&ct.m), loc(m));
        set_loc(m, [0, 1, 2].map(|i| (1.0 - sfac) * a[i] + sfac * b[i]));
    }
}

fn min_max(m: &mut M4, ct: &TarMat, which: i64, offset: f32, flag: i64) {
    let (mut ob, mut tar) = (*m, ct.m);
    let use_rot = flag & 4 != 0;
    if use_rot {
        ob = bm::mul(&mm::inv(&tar), &ob);
        tar = bm::ID4;
    }
    if !(0..6).contains(&which) {
        return;
    }
    let i = (which % 3) as usize;
    let (v1, v2) = if which < 3 { (tar[3][i], ob[3][i] - offset) } else { (ob[3][i] - offset, tar[3][i]) };
    if v1 > v2 {
        ob[3][i] = tar[3][i] + offset;
        if use_rot { *m = bm::mul(&ct.m, &ob) } else { m[3] = ob[3] }
    }
}

fn pivot(m: &mut M4, ct: Option<&TarMat>, offset: V3, axis: i64, flag: i64, order: i64) {
    let axis = axis.clamp(-1, 5);
    if axis != -1 {
        let e = rot::mat4_to_eul(m, order);
        if axis < 3 {
            if e[axis as usize] > 0.0 {
                return;
            }
        } else if e[(axis - 3) as usize] < 0.0 {
            return;
        }
    }
    let mut piv = match ct {
        Some(t) => add(loc(&t.m), offset),
        None if flag & 1 == 0 => add(loc(m), offset),
        None => offset,
    };
    let mut r = m3(m);
    normalize3(&mut r);
    let (ax, angle) = rot::mat3n_to_axis_angle(&r);
    if angle != 0.0 {
        let v = sub(piv, loc(m));
        let d = dot(ax, ax);
        let dvec = if d == 0.0 { [0.0; 3] } else { mul(ax, dot(v, ax) / d) };
        piv = sub(piv, dvec);
    }
    let v = mul3v(&r, sub(loc(m), piv));
    set_loc(m, add(piv, v));
}

pub fn eval(con: &Con, m: &mut M4, tars: &[Option<TarMat>], order: i64, ob_world: &M4) -> Outcome {
    let t0 = tars.first().and_then(|t| t.as_ref());
    match (&con.data, t0) {
        (Data::Ik(_) | Data::Other | Data::Action { .. } | Data::FollowPath { .. } | Data::ClampTo { .. } | Data::SplineIk { .. }, _) => return Outcome::Unsupported,
        (Data::LocLimit { lim, flag }, _) => {
            let mut l = loc(m);
            clamp_lim(&mut l, lim, *flag);
            set_loc(m, l);
        }
        (Data::RotLimit { lim, flag, order: eo, legacy }, _) => {
            ortho_stable(m, false);
            if flag & 7 != 0 {
                let ro = if *eo != 0 { *eo } else { order };
                let (l, s, mut e) = (loc(m), size(m), rot::mat4_to_eul(m, ro));
                for i in 0..3 {
                    if flag & (1 << i) != 0 {
                        let (lo, hi) = (lim[2 * i], lim[2 * i + 1]);
                        e[i] = if *legacy { if e[i] < lo { lo } else if e[i] > hi { hi } else { e[i] } } else { clamp_angle(e[i], lo, hi) };
                    }
                }
                *m = loc_eul_size(l, e, s, ro);
            }
        }
        (Data::SizeLimit { lim, flag }, _) => {
            let ob = size(m);
            let mut s = ob;
            clamp_lim(&mut s, lim, *flag);
            let k: V3 = [0, 1, 2].map(|i| if ob[i] != 0.0 { s[i] / ob[i] } else { 1.0 });
            rescale(m, k);
        }
        (Data::SameVol { axis, mode, volume }, _) => {
            let ob = size(m);
            let ax = (*axis).clamp(0, 2) as usize;
            let total = match mode {
                1 => ob[ax] * ob[ax] * ob[ax],
                2 => ob[ax],
                _ => ob[0] * ob[1] * ob[2],
            };
            let fac = if total != 0.0 { (volume / total).sqrt() } else { 1.0 };
            let mut k = [fac; 3];
            k[ax] = 1.0;
            rescale(m, k);
        }
        (Data::Armature { .. }, Some(sum)) => *m = bm::mul(&sum.m, m),
        (Data::Pivot { offset, axis, flag }, t) => pivot(m, t, *offset, *axis, *flag, order),
        (_, None) => {}
        (Data::ChildOf { flag, inv }, Some(t)) => {
            child_of(m, t, *flag, inv, order, ob_world);
            return Outcome::WorldOnce;
        }
        (Data::LocLike { flag }, Some(t)) => {
            let off = if flag & 128 != 0 { loc(m) } else { [0.0; 3] };
            for i in 0..3 {
                if flag & (1 << i) != 0 {
                    m[3][i] = t.m[3][i] * if flag & (1 << (4 + i)) != 0 { -1.0 } else { 1.0 } + off[i];
                }
            }
        }
        (Data::RotLike { flag, order: eo, mix }, Some(t)) => rot_like(m, t, *flag, if *eo != 0 { *eo } else { order }, *mix),
        (Data::SizeLike { flag, power }, Some(t)) => size_like(m, t, *flag, *power),
        (Data::TransLike { flag, mix }, Some(t)) => {
            let mut tm = t.m;
            if flag & 1 != 0 {
                ortho_stable(&mut tm, false);
            }
            *m = match mix {
                5 => bm::mul(&tm, m),
                6 => bm::mul(m, &tm),
                1 => mul_channels(&tm, m, false),
                2 => mul_channels(m, &tm, false),
                3 => mul_channels(&tm, m, true),
                4 => mul_channels(m, &tm, true),
                _ => tm,
            };
        }
        (Data::TrackTo { axis, up, flags }, Some(t)) => tr::track_to(m, &t.m, *axis, *up, flags & 1 != 0),
        (Data::DampTrack { track }, Some(t)) => tr::damp(m, sub(loc(&t.m), loc(m)), *track),
        (Data::LockTrack { track, lock }, Some(t)) => tr::lock_track(m, &t.m, *track, *lock),
        (Data::StretchTo { flag, volmode, plane, orglength, bulge, bmin, bmax, bsmooth }, Some(t)) => {
            tr::stretch_to(m, &t.m, &tr::Stretch { flag: *flag, volmode: *volmode, plane: *plane, orglength: *orglength, bulge: *bulge, bmin: *bmin, bmax: *bmax, bsmooth: *bsmooth })
        }
        (Data::DistLimit { dist, soft, flag, mode }, Some(t)) => dist_limit(m, t, *dist, *soft, *flag, *mode),
        (Data::MinMax { which, offset, flag }, Some(t)) => min_max(m, t, *which, *offset, *flag),
        (Data::Transform(d), Some(t)) => transform(m, t, d, order),
    }
    Outcome::Done
}
