use crate::blend_ik::{Kind, Seg};
use crate::blend_ikjac::Jac;
use crate::blend_ikm::*;

enum Task {
    Pos { seg: usize, goal: V, weight: f64, clamp: f64 },
    Rot { seg: usize, goal: M, weight: f64 },
}

struct Pole {
    tip: usize,
    goal: V,
    polegoal: V,
    angle: f32,
    get: bool,
}

#[derive(Default)]
pub struct Ik {
    pub segs: Vec<Seg>,
    tasks: Vec<Task>,
    pole: Option<Pole>,
}

impl Ik {
    pub fn create(&mut self, flag: i64) -> usize {
        let pick = |f: i64, translate: bool| -> Option<Seg> {
            let axes: Vec<usize> = (0..3).filter(|i| f & (1 << i) != 0).collect();
            Some(match (axes.len(), translate) {
                (0, _) => return None,
                (_, true) => Seg::new(Kind::Trans, &axes),
                (1, false) => Seg::new(Kind::Rev(axes[0]), &[]),
                (2, false) if axes == [0, 2] => Seg::new(Kind::Swing, &[]),
                (2, false) => Seg::new(Kind::Elbow(if axes[0] == 0 { 0 } else { 2 }), &[]),
                _ => Seg::new(Kind::Sph, &[]),
            })
        };
        let (rot, trans) = (pick(flag, false), pick(flag >> 3, true));
        let id = self.segs.len();
        match (rot, trans) {
            (None, None) => self.segs.push(Seg::new(Kind::Null, &[])),
            (None, Some(t)) => self.segs.push(t),
            (Some(r), None) => self.segs.push(r),
            (Some(mut r), Some(mut t)) => {
                r.composite = Some(id + 1);
                r.children.insert(0, id + 1);
                t.parent = Some(id);
                self.segs.push(r);
                self.segs.push(t);
            }
        }
        id
    }

    fn tail(&self, seg: usize) -> usize {
        self.segs[seg].composite.unwrap_or(seg)
    }

    pub fn set_parent(&mut self, seg: usize, parent: Option<usize>) {
        let Some(p) = parent.map(|p| self.tail(p)) else { return };
        self.segs[seg].parent = Some(p);
        self.segs[p].children.insert(0, seg);
    }

    pub fn set_transform(&mut self, seg: usize, start: V, rest: &M, basis: &M, length: f64) {
        match self.segs[seg].composite {
            Some(c) => {
                self.segs[seg].set_transform(start, rest, basis, 0.0);
                self.segs[c].set_transform([0.0; 3], &ID, &ID, length);
            }
            None => self.segs[seg].set_transform(start, rest, basis, length),
        }
    }

    fn pick_axis(&self, seg: usize, axis: usize) -> Option<(usize, usize)> {
        if axis < 3 {
            return Some((seg, axis));
        }
        if self.segs[seg].translational() {
            return Some((seg, axis - 3));
        }
        self.segs[seg].composite.filter(|c| self.segs[*c].translational()).map(|c| (c, axis - 3))
    }

    pub fn set_limit(&mut self, seg: usize, axis: usize, lmin: f32, lmax: f32) {
        if let Some((s, a)) = self.pick_axis(seg, axis) {
            self.segs[s].set_limit(a, lmin as f64, lmax as f64);
        }
    }

    pub fn set_stiffness(&mut self, seg: usize, axis: usize, stiffness: f32) {
        if stiffness < 0.0 {
            return;
        }
        let st = (stiffness as f64).min(1.0 - 0.01f32 as f64) as f32;
        let weight = (1.0f32 - st) as f64;
        if let Some((s, a)) = self.pick_axis(seg, axis) {
            self.segs[s].set_weight(a, weight);
        }
    }

    pub fn add_goal(&mut self, tip: usize, goal: V, weight: f32) {
        let seg = self.tail(tip);
        let (mut clamp, mut num, mut s) = (0.0, 0usize, Some(seg));
        while let Some(k) = s {
            clamp += self.segs[k].max_ext;
            num += 1;
            s = self.segs[k].parent;
        }
        self.tasks.push(Task::Pos { seg, goal, weight: weight as f64, clamp: clamp / (2 * num) as f64 });
    }

    pub fn add_goal_orientation(&mut self, tip: usize, goal: M, weight: f32) {
        let seg = self.tail(tip);
        self.tasks.push(Task::Rot { seg, goal, weight: weight as f64 });
    }

    pub fn set_pole(&mut self, tip: usize, goal: V, polegoal: V, angle: f32, get: bool) {
        self.pole = Some(Pole { tip: self.tail(tip), goal, polegoal, angle: if get { 0.0 } else { angle }, get });
    }

    fn update_transform(&mut self, seg: usize, glin: &M, gpos: V) {
        let s = &mut self.segs[seg];
        s.gstart = add(gpos, mv(glin, s.start));
        s.glin = mm(&mm(glin, &s.rest), &s.basis);
        s.gpos = add(s.gstart, mv(&s.glin, s.trans));
        let (lin, pos, kids) = (s.glin, s.gpos, s.children.clone());
        for c in kids {
            self.update_transform(c, &lin, pos);
        }
    }

    fn constrain_pole(&mut self, root: usize, rlin: &mut M, rpos: &mut V) {
        let Some(p) = &self.pole else { return };
        if self.tasks.iter().filter(|t| matches!(t, Task::Pos { .. })).count() >= 2 {
            self.pole = None;
            return;
        }
        let (tip, goal, polegoal, pa, get) = (p.tip, p.goal, p.polegoal, p.angle as f64, p.get);
        self.update_transform(root, rlin, *rpos);
        let (rootpos, endpos, rb) = (self.segs[root].gstart, self.segs[tip].gpos, self.segs[root].glin);
        let dir = unit(sub(endpos, rootpos));
        let (rootx, rootz) = (col(&rb, 0), col(&rb, 2));
        let up = add(scale(rootx, pa.cos()), scale(rootz, pa.sin()));
        let poledir = if get { dir } else { unit(sub(goal, rootpos)) };
        let poleup = unit(sub(polegoal, rootpos));
        let m0 = unit(cross(dir, up));
        let mat: M = [m0, cross(m0, dir), scale(dir, -1.0)];
        let p0 = unit(cross(poledir, poleup));
        let polemat: M = [p0, cross(p0, poledir), scale(poledir, -1.0)];
        if get {
            let mut ang = angle_between(mat[1], polemat[1]) as f32 as f64;
            let dt = dot(rootz, add(scale(mat[1], ang.cos()), scale(mat[0], ang.sin())));
            if dt > 0.0 {
                ang = -ang;
            }
            if let Some(p) = &mut self.pole {
                (p.angle, p.get) = (ang as f32, false);
            }
            self.constrain_pole(root, rlin, rpos);
        } else {
            let t = mm(&tr(&polemat), &mat);
            *rlin = mm(&t, rlin);
            *rpos = mv(&t, *rpos);
        }
    }

    pub fn solve(&mut self, root: usize, max_iterations: i64) -> bool {
        let mut order = Vec::new();
        let mut stack = vec![root];
        while let Some(s) = stack.pop() {
            order.push(s);
            stack.extend(self.segs[s].children.iter().rev());
        }
        let mut ndof = 0;
        for &s in &order {
            self.segs[s].dof_id = ndof;
            ndof += self.segs[s].ndof;
        }
        let total: f64 = self.tasks.iter().map(|t| match t {
            Task::Pos { weight, .. } | Task::Rot { weight, .. } => *weight,
        }).sum();
        if ndof == 0 || self.tasks.is_empty() || total.abs() < EPS {
            return false;
        }
        for t in &mut self.tasks {
            match t {
                Task::Pos { weight, .. } | Task::Rot { weight, .. } => *weight = (*weight / total).sqrt(),
            }
        }
        let mut jac = Jac::new(ndof, self.tasks.len() * 3);
        for &s in &order {
            for i in 0..self.segs[s].ndof {
                jac.set_dof_weight(self.segs[s].dof_id + i, self.segs[s].weight[i]);
            }
        }
        let length: f64 = order.iter().map(|s| self.segs[*s].max_ext).sum();
        let sc = if length == 0.0 { 1.0f32 } else { (1.0 / length) as f32 };
        self.rescale(&order, sc as f64);
        let (mut rlin, mut rpos) = (ID, [0.0; 3]);
        self.constrain_pole(root, &mut rlin, &mut rpos);
        self.update_transform(root, &rlin, rpos);
        let mut solved = false;
        for it in 0..max_iterations {
            self.update_transform(root, &rlin, rpos);
            for (id, t) in self.tasks.iter().enumerate() {
                Self::jacobian(&self.segs, t, id * 3, &mut jac);
            }
            let mut norm = 0.0f64;
            loop {
                jac.invert();
                if !self.update_angles(&order, &mut jac, &mut norm) {
                    break;
                }
            }
            for &s in &order {
                self.segs[s].locked = [false; 3];
            }
            norm = norm.max(jac.angle_update_norm());
            if norm < 1e-3 && it > 10 {
                solved = true;
                break;
            }
        }
        if self.pole.is_some() {
            self.segs[root].prepend_basis(&rlin);
        }
        self.rescale(&order, (1.0f32 / sc) as f64);
        solved
    }

    fn rescale(&mut self, order: &[usize], s: f64) {
        for t in &mut self.tasks {
            if let Task::Pos { goal, clamp, .. } = t {
                *goal = scale(*goal, s);
                *clamp *= s;
            }
        }
        for &k in order {
            self.segs[k].scale(s);
        }
        if let Some(p) = &mut self.pole {
            (p.goal, p.polegoal) = (scale(p.goal, s), scale(p.polegoal, s));
        }
    }

    fn jacobian(segs: &[Seg], t: &Task, id: usize, jac: &mut Jac) {
        match t {
            Task::Pos { seg, goal, weight, clamp } => {
                let pos = segs[*seg].gpos;
                let mut d = sub(*goal, pos);
                let l = norm(d);
                if l > *clamp {
                    d = scale(d, clamp / l);
                }
                jac.set_betas(id, scale(d, *weight));
                let mut s = Some(*seg);
                while let Some(k) = s {
                    let p = sub(segs[k].gstart, pos);
                    for i in 0..segs[k].ndof {
                        let axis = scale(segs[k].axis(i), *weight);
                        if segs[k].translational() {
                            jac.set_derivatives(id, segs[k].dof_id + i, axis, 1e2);
                        } else {
                            jac.set_derivatives(id, segs[k].dof_id + i, cross(p, axis), 1e0);
                        }
                    }
                    s = segs[k].parent;
                }
            }
            Task::Rot { seg, goal, weight } => {
                let d = tr(&mm(goal, &tr(&segs[*seg].glin)));
                let d_rot = scale([d[2][1] - d[1][2], d[0][2] - d[2][0], d[1][0] - d[0][1]], -0.5);
                jac.set_betas(id, scale(d_rot, *weight));
                let mut s = Some(*seg);
                while let Some(k) = s {
                    for i in 0..segs[k].ndof {
                        if segs[k].translational() {
                            jac.set_derivatives(id, segs[k].dof_id + i, [0.0; 3], 1e2);
                        } else {
                            jac.set_derivatives(id, segs[k].dof_id + i, scale(segs[k].axis(i), *weight), 1e0);
                        }
                    }
                    s = segs[k].parent;
                }
            }
        }
    }

    fn update_angles(&mut self, order: &[usize], jac: &mut Jac, norm: &mut f64) -> bool {
        let (mut min_abs, mut min_delta, mut min_seg, mut min_dof) = (1e10f64, [0.0; 3], None, 0usize);
        let (mut delta, mut clamp, mut locked) = ([0.0; 3], [false; 3], false);
        for &k in order {
            let (id, n) = (self.segs[k].dof_id, self.segs[k].ndof);
            let dq: V = [0, 1, 2].map(|i| if i < n { jac.d_theta[id + i] } else { 0.0 });
            if self.segs[k].update_angle(dq, &mut delta, &mut clamp) {
                for i in 0..n {
                    if clamp[i] && !self.segs[k].locked[i] {
                        let ad = delta[i].abs();
                        if ad < EPS {
                            for (dof, d) in self.segs[k].lock(i, delta) {
                                jac.lock(dof, d);
                            }
                            locked = true;
                        } else if ad < min_abs {
                            (min_abs, min_delta, min_seg, min_dof) = (ad, delta, Some(k), i);
                        }
                    }
                }
            }
        }
        if let Some(k) = min_seg {
            for (dof, d) in self.segs[k].lock(min_dof, min_delta) {
                jac.lock(dof, d);
            }
            locked = true;
            *norm = norm.max(min_abs);
        }
        if !locked {
            for &k in order {
                self.segs[k].locked = [false; 3];
                self.segs[k].apply();
            }
        }
        locked
    }
}
