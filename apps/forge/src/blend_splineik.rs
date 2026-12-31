use crate::blend_con::Data;
use crate::blend_curve::Path;
use crate::blend_m4::{inv, m3, m4, mul3, mul3v, normalize3, M3};
use crate::blend_mesh::{self as bm, ID4};
use crate::blend_rot::axis_angle_to_mat3;
use crate::blend_solve::{DONE, NEW, READY, Solver};
use engine_core_mesh::v::*;

fn tail_on_spline(path: &Path, head: V3, radius: f32, prev_seg: usize, guess: f32) -> (usize, V3, f32, f32) {
    let (acc, pts) = (&path.accum, &path.pts);
    let max_seg = acc.len() - 1;
    let spline_len = path.length();
    let guessed = guess * spline_len;
    let mut seg = prev_seg;
    while seg < max_seg && guessed > acc[seg] {
        seg += 1;
    }
    let mut bp = seg + 1;
    let at = |k: usize| &pts[k % pts.len()];
    let mut prev = bp - 1;
    while dist(head, at(bp).vec) < radius {
        if bp > max_seg {
            break;
        }
        prev = bp % pts.len();
        bp += 1;
    }
    let (b, pv) = (at(bp), &pts[prev]);
    let eps = 1f32.max(len(head)).max(len(b.vec)) * f32::EPSILON;
    let start = if prev_seg + 1 == bp { head } else { pv.vec };
    let mix = |t: f32| [0, 1, 2].map(|c| (1.0 - t) * start[c] + t * b.vec[c]);
    let shell = |p: V3| radius - dist(head, p);
    let (mut x0, mut x1) = (0f32, 1f32);
    let mut x1p = mix(x1);
    for _ in 0..10 {
        x1p = mix(x1);
        let (f0, f1) = (shell(mix(x0)), shell(x1p));
        if f1.abs() <= eps || f0 == f1 {
            break;
        }
        let x2 = x1 - f1 * (x1 - x0) / (f1 - f0);
        (x0, x1) = (x1, x2);
    }
    let tail = x1p;
    let prev_len = if bp >= 2 { acc[bp - 2] } else { 0.0 };
    let isect = dist(pv.vec, tail);
    let frac = isect / dist(pv.vec, b.vec);
    let pos = (prev_len + isect) / spline_len;
    let rad = if pos > 1.0 { b.radius } else { (1.0 - frac) * pv.radius + frac * b.radius };
    (bp - 1, tail, pos, rad)
}

fn axis_sort(v: V3) -> [usize; 3] {
    let (mut v, mut o) = (v, [0usize, 1, 2]);
    let sw = |v: &mut V3, o: &mut [usize; 3], a: usize, b: usize| {
        v.swap(a, b);
        o.swap(a, b);
    };
    if v[0] < v[1] {
        if v[2] < v[0] {
            sw(&mut v, &mut o, 0, 2);
        }
    } else if v[1] < v[2] {
        sw(&mut v, &mut o, 0, 1);
    } else {
        sw(&mut v, &mut o, 0, 2);
    }
    if v[2] < v[1] {
        sw(&mut v, &mut o, 1, 2);
    }
    o
}

impl Solver<'_> {
    pub(crate) fn spline(&mut self, t: usize) {
        if self.spl_done[t] {
            return;
        }
        self.spl_done[t] = true;
        let (a, plan) = (self.a, self.plan);
        let sp = &plan.splines[t];
        let n = sp.chain.len();
        for &b in sp.chain.iter().rev() {
            if self.state[b] != DONE {
                self.state[b] = NEW;
                self.where_is(b);
                self.state[b] = READY;
            }
        }
        let con = self.con_now(sp.tip, sp.con);
        let cut = match (&con.data, con.on() && con.enforce != 0.0) {
            (Data::SplineIk { .. }, true) => con.tars.first().and_then(|x| self.curve_of(sp.tip, x.ob)),
            _ => None,
        };
        let (Data::SplineIk { flag, xz, y, bulge, points, .. }, Some(cut)) = (&con.data, cut) else {
            sp.chain.iter().for_each(|b| self.finish(*b));
            return;
        };
        let Some(path) = cut.path() else {
            sp.chain.iter().for_each(|b| self.finish(*b));
            return;
        };
        let (flag, xz, y, enforce) = (*flag, *xz, *y, con.enforce);
        let lens: Vec<f32> = sp.chain.iter().map(|b| a.bones[*b].length).collect();
        let tot: f32 = lens.iter().sum();
        let mut pts = if flag & 1 != 0 && points.len() == n + 1 {
            points.clone()
        } else {
            let mut p = vec![1.0f32];
            for i in 0..n {
                p.push(p[i] - if flag & 8 != 0 || tot == 0.0 { 1.0 / n as f32 } else { lens[i] / tot });
            }
            p
        };
        pts[n] = pts[n].max(0.0);
        let spline_len = path.length();
        let (cw, iw) = (cut.now.world, inv(&self.world));
        let to_arm = |p: V3, rad: f32, radius: &mut f32| -> V3 {
            *radius = (rad + *radius) / 2.0;
            bm::apply(&iw, if flag & 2 == 0 { bm::apply(&cw, p) } else { p })
        };
        let mut curve_pos = 0f32;
        let curve_scale = if y != 1 && tot != 0.0 { tot / spline_len } else { 1.0 };
        let (mut locrot, mut prev_tail, mut prev_rad, mut prev_seg) = (ID4, [0f32; 3], 1f32, 0usize);
        for index in (0..n).rev() {
            let b = sp.chain[index];
            let (old, blen) = (self.pose[b], a.bones[b].length);
            if blen < f32::EPSILON {
                let (p, _, pt) = path.at(curve_pos);
                let mut r = pt.radius;
                let p = to_arm(p, pt.radius, &mut r);
                self.pose[b][3] = [p[0], p[1], p[2], 1.0];
                continue;
            }
            let old_tail: V3 = [0, 1, 2].map(|c| old[3][c] + old[1][c] * blen);
            let mut head = bm::apply(&locrot, [old[3][0], old[3][1], old[3][2]]);
            let mut tail = bm::apply(&locrot, old_tail);
            let orig_head = head;
            let curve_len = pts[index] - pts[index + 1];
            let bone_len = dist(head, tail);
            let start = curve_pos;
            let pose_scale = bone_len / blen;
            let mut end = start + curve_len * if y == 2 { pose_scale } else { 1.0 } * curve_scale;
            curve_pos = end;
            let (mut radius, mut blend) = (1f32, 0f32);
            if start < 1.0 {
                let (vec, mut rad) = if start == 0.0 {
                    let (p, _, pt) = path.at(start);
                    (p, pt.radius)
                } else {
                    (prev_tail, prev_rad)
                };
                radius = rad;
                head = to_arm(vec, rad, &mut radius);
                if y != 1 {
                    let (seg, tp, pos, r2) = tail_on_spline(path, vec, if y == 2 { bone_len } else { blen }, prev_seg, end);
                    (prev_seg, prev_tail, prev_rad, end, rad) = (seg, tp, r2, pos, r2);
                    tail = to_arm(tp, rad, &mut radius);
                    curve_pos = end;
                } else {
                    let (p, _, pt) = path.at(end);
                    (prev_tail, prev_rad) = (p, pt.radius);
                    tail = to_arm(p, pt.radius, &mut radius);
                }
                blend = if end >= 1.0 { (1.0 - start) / (end - start) } else { 1.0 };
            }
            let mut spline_vec = sub(tail, head);
            let mut scale_fac = len(spline_vec) / blen;
            let mut base: M3 = m3(&bm::mul(&locrot, &old));
            let mut rmat = base;
            normalize3(&mut rmat);
            crate::blend_m4::normalize_v(&mut spline_vec);
            let mut raxis = cross(rmat[1], spline_vec);
            if crate::blend_m4::normalize_v(&mut raxis) < f32::EPSILON {
                let mut tmp = [0f32; 3];
                tmp[axis_sort(spline_vec)[1]] = 1.0;
                raxis = cross(tmp, spline_vec);
            }
            let rangle = dot(rmat[1], spline_vec).clamp(-1.0, 1.0).acos() * enforce * blend;
            let mut ax = raxis;
            let dmat = if crate::blend_m4::normalize_v(&mut ax) == 0.0 { crate::blend_m4::ID3 } else { axis_angle_to_mat3(ax, rangle) };
            let mut pm = mul3(&dmat, &rmat);
            normalize3(&mut pm);
            base = mul3(&dmat, &base);
            let lr3 = mul3(&dmat, &m3(&locrot));
            for c in 0..3 {
                (locrot[c][0], locrot[c][1], locrot[c][2]) = (lr3[c][0], lr3[c][1], lr3[c][2]);
            }
            let lt = mul3v(&dmat, [locrot[3][0], locrot[3][1], locrot[3][2]]);
            (locrot[3][0], locrot[3][1], locrot[3][2]) = (lt[0], lt[1], lt[2]);
            pm[1] = mul(pm[1], scale_fac);
            if xz != 0 {
                if xz == 1 || flag & 128 != 0 {
                    pm[0] = mul(pm[0], len([old[0][0], old[0][1], old[0][2]]));
                    pm[2] = mul(pm[2], len([old[2][0], old[2][1], old[2][2]]));
                    scale_fac /= pose_scale;
                }
                let s = match xz {
                    2 if scale_fac.abs() != 0.0 => (1.0 / scale_fac.abs()).clamp(0.0001, 100000.0),
                    3 if scale_fac.abs() != 0.0 => {
                        let mut bu = (1.0 / scale_fac.abs()).powf(bulge[0]);
                        let soft = |range: f32, d: f32| if range > 0.0 { range * (d / range).atan() / std::f32::consts::FRAC_PI_2 } else { 0.0 };
                        if bu > 1.0 && flag & 64 != 0 {
                            let bmax = bulge[2].max(1.0);
                            let (hard, sf) = (bu.min(bmax), 1.0 + soft(bmax - 1.0, bu - 1.0));
                            bu = bulge[3] * sf + (1.0 - bulge[3]) * hard;
                        }
                        if bu < 1.0 && flag & 32 != 0 {
                            let bmin = bulge[1].clamp(0.0, 1.0);
                            let (hard, sf) = (bu.max(bmin), 1.0 - soft(1.0 - bmin, 1.0 - bu));
                            bu = bulge[3] * sf + (1.0 - bulge[3]) * hard;
                        }
                        bu.sqrt()
                    }
                    _ => 1.0,
                };
                (pm[0], pm[2]) = (mul(pm[0], s), mul(pm[2], s));
            }
            if flag & 16 == 0 {
                (pm[0], pm[2]) = (mul(pm[0], radius), mul(pm[2], radius));
            }
            let k = enforce * blend;
            for c in 0..3 {
                pm[c] = [0, 1, 2].map(|r| base[c][r] + (pm[c][r] - base[c][r]) * k);
            }
            if flag & 2 != 0 || (enforce < 1.0 && index < n - 1) {
                head = orig_head;
            } else if enforce < 1.0 {
                head = [0, 1, 2].map(|c| orig_head[c] + (head[c] - orig_head[c]) * enforce);
            }
            let mut out = m4(&pm);
            out[3] = [head[0], head[1], head[2], 1.0];
            self.pose[b] = out;
            let ot = mul3v(&m3(&locrot), old_tail);
            for c in 0..3 {
                locrot[3][c] = head[c] + pm[1][c] * blen - ot[c];
            }
        }
        sp.chain.iter().for_each(|b| self.finish(*b));
    }
}
