use crate::blend_ikm::*;
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Null,
    Sph,
    Rev(usize),
    Swing,
    Elbow(usize),
    Trans,
}

#[derive(Clone)]
pub struct Seg {
    pub kind: Kind,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub composite: Option<usize>,
    pub start: V,
    pub rest: M,
    pub basis: M,
    pub trans: V,
    pub orig_basis: M,
    pub orig_trans: V,
    pub max_ext: f64,
    pub gstart: V,
    pub glin: M,
    pub gpos: V,
    pub ndof: usize,
    pub dof_id: usize,
    pub locked: [bool; 3],
    pub weight: [f64; 3],
    pub(crate) new_basis: M,
    pub(crate) lim: [bool; 3],
    pub(crate) min: [f64; 2],
    pub(crate) max: [f64; 2],
    pub(crate) min_y: f64,
    pub(crate) max_y: f64,
    pub(crate) locked_a: V,
    pub(crate) angle: f64,
    pub(crate) new_angle: f64,
    pub(crate) twist: f64,
    pub(crate) new_twist: f64,
    pub(crate) cos_t: f64,
    pub(crate) sin_t: f64,
    pub(crate) lim_a: Option<(f64, f64)>,
    pub(crate) lim_t: Option<(f64, f64)>,
    pub(crate) new_trans: V,
    pub(crate) t_on: [bool; 3],
    pub(crate) t_axis: [usize; 3],
    pub(crate) t_lim: [bool; 3],
    pub t_min: V,
    pub t_max: V,
}

impl Seg {
    pub fn new(kind: Kind, t_axes: &[usize]) -> Seg {
        let ndof = match kind {
            Kind::Null => 0,
            Kind::Sph => 3,
            Kind::Rev(_) => 1,
            Kind::Swing | Kind::Elbow(_) => 2,
            Kind::Trans => t_axes.len(),
        };
        let (mut t_on, mut t_axis) = ([false; 3], [0usize; 3]);
        for (i, a) in t_axes.iter().enumerate() {
            (t_on[*a], t_axis[i]) = (true, *a);
        }
        Seg { kind, parent: None, children: Vec::new(), composite: None, start: [0.0; 3], rest: ID, basis: ID, trans: [0.0; 3], orig_basis: ID, orig_trans: [0.0; 3], max_ext: 0.0, gstart: [0.0; 3], glin: ID, gpos: [0.0; 3], ndof, dof_id: 0, locked: [false; 3], weight: [1.0; 3], new_basis: ID, lim: [false; 3], min: [0.0; 2], max: [0.0; 2], min_y: 0.0, max_y: 0.0, locked_a: [0.0; 3], angle: 0.0, new_angle: 0.0, twist: 0.0, new_twist: 0.0, cos_t: 1.0, sin_t: 0.0, lim_a: None, lim_t: None, new_trans: [0.0; 3], t_on, t_axis, t_lim: [false; 3], t_min: [0.0; 3], t_max: [0.0; 3] }
    }

    pub fn translational(&self) -> bool {
        self.kind == Kind::Trans
    }

    fn set_basis(&mut self, b: &M) {
        match self.kind {
            Kind::Null => self.basis = ID,
            Kind::Rev(1) => {
                self.angle = twist_of(b);
                self.basis = rot(self.angle, 1);
            }
            Kind::Rev(ax) => {
                self.angle = euler_angle(b, ax);
                self.basis = rot(self.angle, ax);
            }
            Kind::Swing => self.basis = remove_twist(b),
            Kind::Elbow(ax) => {
                self.twist = twist_of(b);
                self.angle = euler_angle(b, ax);
                self.basis = mm(&rot(self.angle, ax), &rot(self.twist, 1));
            }
            _ => self.basis = *b,
        }
    }

    pub fn set_transform(&mut self, start: V, rest: &M, basis: &M, length: f64) {
        self.max_ext = norm(start) + length;
        self.start = start;
        self.rest = *rest;
        self.orig_basis = *basis;
        self.set_basis(basis);
        self.trans = [0.0, length, 0.0];
        self.orig_trans = self.trans;
    }

    pub fn basis_change(&self) -> M {
        mm(&tr(&self.orig_basis), &self.basis)
    }

    pub fn prepend_basis(&mut self, m: &M) {
        self.basis = mm(&mm(&mm(&inverse(&self.rest), m), &self.rest), &self.basis);
    }

    pub fn axis(&self, dof: usize) -> V {
        match self.kind {
            Kind::Null => [0.0; 3],
            Kind::Sph => col(&self.glin, dof),
            Kind::Rev(ax) => col(&self.glin, ax),
            Kind::Swing => col(&self.glin, if dof == 0 { 0 } else { 2 }),
            Kind::Elbow(ax) => {
                if dof == 0 {
                    mv(&self.glin, if ax == 0 { [self.cos_t, 0.0, self.sin_t] } else { [-self.sin_t, 0.0, self.cos_t] })
                } else {
                    col(&self.glin, 1)
                }
            }
            Kind::Trans => col(&self.glin, self.t_axis[dof]),
        }
    }

    pub fn set_limit(&mut self, axis: usize, lmin: f64, lmax: f64) {
        if lmin > lmax {
            return;
        }
        if self.kind == Kind::Trans {
            (self.t_min[axis], self.t_max[axis], self.t_lim[axis]) = (lmin, lmax, true);
            return;
        }
        let (lo, hi) = (lmin.clamp(-PI, PI), lmax.clamp(-PI, PI));
        match self.kind {
            Kind::Sph | Kind::Swing => {
                if axis == 1 {
                    if self.kind == Kind::Sph {
                        (self.min_y, self.max_y, self.lim[1]) = (lo, hi, true);
                    }
                } else {
                    let (a, b) = ((lo * 0.5).sin(), (hi * 0.5).sin());
                    let k = if axis == 0 { 0 } else { 1 };
                    (self.min[k], self.max[k], self.lim[axis]) = (-b, -a, true);
                }
            }
            Kind::Rev(ax) if ax == axis => self.lim_a = Some((lo, hi)),
            Kind::Elbow(ax) => {
                if axis == 1 {
                    self.lim_t = Some((lo, hi));
                } else if axis == ax {
                    self.lim_a = Some((lo, hi));
                }
            }
            _ => {}
        }
    }

    pub fn set_weight(&mut self, axis: usize, w: f64) {
        match self.kind {
            Kind::Sph => self.weight[axis] = w,
            Kind::Rev(ax) if ax == axis => self.weight[0] = w,
            Kind::Swing if axis == 0 => self.weight[0] = w,
            Kind::Swing if axis == 2 => self.weight[1] = w,
            Kind::Elbow(ax) if ax == axis => self.weight[0] = w,
            Kind::Elbow(_) if axis == 1 => self.weight[1] = w,
            Kind::Trans => {
                for i in 0..self.ndof {
                    if self.t_axis[i] == axis {
                        self.weight[i] = w;
                    }
                }
            }
            _ => {}
        }
    }

    pub fn scale(&mut self, s: f64) {
        self.start = scale(self.start, s);
        self.trans = scale(self.trans, s);
        self.orig_trans = scale(self.orig_trans, s);
        self.gstart = scale(self.gstart, s);
        self.gpos = scale(self.gpos, s);
        self.max_ext *= s;
        if self.kind == Kind::Trans {
            self.t_min[0] *= s * s * s;
            self.t_max[1] *= s * s * s;
            self.new_trans = scale(self.new_trans, s);
        }
    }
}
