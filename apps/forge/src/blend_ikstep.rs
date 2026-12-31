use crate::blend_ik::{Kind, Seg};
use crate::blend_ikm::*;

impl Seg {
    pub fn update_angle(&mut self, dq: V, delta: &mut V, clamp: &mut [bool; 3]) -> bool {
        match self.kind {
            Kind::Null => false,
            Kind::Sph => self.update_sph(dq, delta, clamp),
            Kind::Swing => self.update_swing(dq, delta, clamp),
            Kind::Rev(_) => {
                if self.locked[0] {
                    return false;
                }
                self.new_angle = self.angle + dq[0];
                clamp[0] = false;
                let Some((lo, hi)) = self.lim_a else { return false };
                if self.new_angle > hi {
                    delta[0] = hi - self.angle;
                } else if self.new_angle < lo {
                    delta[0] = lo - self.angle;
                } else {
                    return false;
                }
                clamp[0] = true;
                self.new_angle = self.angle + delta[0];
                true
            }
            Kind::Elbow(_) => {
                if self.locked[0] && self.locked[1] {
                    return false;
                }
                (clamp[0], clamp[1]) = (false, false);
                if !self.locked[0] {
                    self.new_angle = self.angle + dq[0];
                    if let Some((lo, hi)) = self.lim_a {
                        if self.new_angle > hi {
                            (delta[0], self.new_angle, clamp[0]) = (hi - self.angle, hi, true);
                        } else if self.new_angle < lo {
                            (delta[0], self.new_angle, clamp[0]) = (lo - self.angle, lo, true);
                        }
                    }
                }
                if !self.locked[1] {
                    self.new_twist = self.twist + dq[1];
                    if let Some((lo, hi)) = self.lim_t {
                        if self.new_twist > hi {
                            (delta[1], self.new_twist, clamp[1]) = (hi - self.twist, hi, true);
                        } else if self.new_twist < lo {
                            (delta[1], self.new_twist, clamp[1]) = (lo - self.twist, lo, true);
                        }
                    }
                }
                clamp[0] || clamp[1]
            }
            Kind::Trans => {
                let (mut dof, mut clamped) = (0usize, false);
                for i in 0..3 {
                    if !self.t_on[i] {
                        self.new_trans[i] = self.trans[i];
                        continue;
                    }
                    clamp[dof] = false;
                    if !self.locked[dof] {
                        self.new_trans[i] = self.trans[i] + dq[dof];
                        if self.t_lim[i] {
                            if self.new_trans[i] > self.t_max[i] {
                                (delta[dof], self.new_trans[i]) = (self.t_max[i] - self.trans[i], self.t_max[i]);
                                (clamped, clamp[dof]) = (true, true);
                            } else if self.new_trans[i] < self.t_min[i] {
                                (delta[dof], self.new_trans[i]) = (self.t_min[i] - self.trans[i], self.t_min[i]);
                                (clamped, clamp[dof]) = (true, true);
                            }
                        }
                    }
                    dof += 1;
                }
                clamped
            }
        }
    }

    fn update_sph(&mut self, dq: V, delta: &mut V, clamp: &mut [bool; 3]) -> bool {
        if self.locked == [true; 3] {
            return false;
        }
        self.new_basis = rodrigues(dq).map_or(self.basis, |m| mm(&self.basis, &m));
        if self.lim == [false; 3] {
            return false;
        }
        let mut a = sph_params(&self.new_basis);
        for i in 0..3 {
            if self.locked[i] {
                a[i] = self.locked_a[i];
            }
        }
        let (mut ax, mut ay, mut az) = (a[0], a[1], a[2]);
        *clamp = [false; 3];
        if self.lim[1] {
            if a[1] > self.max_y {
                (ay, clamp[1]) = (self.max_y, true);
            } else if a[1] < self.min_y {
                (ay, clamp[1]) = (self.min_y, true);
            }
        }
        if self.lim[0] && self.lim[2] {
            if ellipse_clamp(&mut ax, &mut az, &self.min, &self.max) {
                (clamp[0], clamp[2]) = (true, true);
            }
        } else if self.lim[0] {
            if ax < self.min[0] {
                (ax, clamp[0]) = (self.min[0], true);
            } else if ax > self.max[0] {
                (ax, clamp[0]) = (self.max[0], true);
            }
        } else if self.lim[2] {
            if az < self.min[1] {
                (az, clamp[2]) = (self.min[1], true);
            } else if az > self.max[1] {
                (az, clamp[2]) = (self.max[1], true);
            }
        }
        if *clamp == [false; 3] {
            if self.locked.iter().any(|l| *l) {
                self.new_basis = mm(&swing_matrix(ax, az), &rot(ay, 1));
            }
            return false;
        }
        self.new_basis = mm(&swing_matrix(ax, az), &rot(ay, 1));
        *delta = axis_angle_of(&mm(&tr(&self.basis), &self.new_basis));
        if !(self.locked[0] || self.locked[2]) && (clamp[0] || clamp[2]) {
            (self.locked_a[0], self.locked_a[2]) = (ax, az);
        }
        if !self.locked[1] && clamp[1] {
            self.locked_a[1] = ay;
        }
        true
    }

    fn update_swing(&mut self, dq: V, delta: &mut V, clamp: &mut [bool; 3]) -> bool {
        if self.locked[0] && self.locked[1] {
            return false;
        }
        self.new_basis = rodrigues([dq[0], 0.0, dq[1]]).map_or(self.basis, |m| remove_twist(&mm(&self.basis, &m)));
        if !self.lim[0] && !self.lim[2] {
            return false;
        }
        let a = sph_params(&self.new_basis);
        let (mut ax, mut az) = (0.0, 0.0);
        (clamp[0], clamp[1]) = (false, false);
        if self.lim[0] && self.lim[2] {
            (ax, az) = (a[0], a[2]);
            if ellipse_clamp(&mut ax, &mut az, &self.min, &self.max) {
                (clamp[0], clamp[1]) = (true, true);
            }
        } else if self.lim[0] {
            if ax < self.min[0] {
                (ax, clamp[0]) = (self.min[0], true);
            } else if ax > self.max[0] {
                (ax, clamp[0]) = (self.max[0], true);
            }
        } else if self.lim[2] {
            if az < self.min[1] {
                (az, clamp[1]) = (self.min[1], true);
            } else if az > self.max[1] {
                (az, clamp[1]) = (self.max[1], true);
            }
        }
        if !clamp[0] && !clamp[1] {
            return false;
        }
        self.new_basis = swing_matrix(ax, az);
        *delta = axis_angle_of(&mm(&tr(&self.basis), &self.new_basis));
        delta[1] = delta[2];
        delta[2] = 0.0;
        true
    }

    pub fn lock(&mut self, dof: usize, delta: V) -> Vec<(usize, f64)> {
        match self.kind {
            Kind::Sph if dof == 1 => {
                self.locked[1] = true;
                vec![(self.dof_id + 1, delta[1])]
            }
            Kind::Sph => {
                (self.locked[0], self.locked[2]) = (true, true);
                vec![(self.dof_id, delta[0]), (self.dof_id + 2, delta[2])]
            }
            Kind::Swing => {
                (self.locked[0], self.locked[1]) = (true, true);
                vec![(self.dof_id, delta[0]), (self.dof_id + 1, delta[1])]
            }
            Kind::Rev(_) => {
                self.locked[0] = true;
                vec![(self.dof_id, delta[0])]
            }
            Kind::Elbow(_) | Kind::Trans => {
                self.locked[dof] = true;
                vec![(self.dof_id + dof, delta[dof])]
            }
            Kind::Null => Vec::new(),
        }
    }

    pub fn apply(&mut self) {
        match self.kind {
            Kind::Sph | Kind::Swing => self.basis = self.new_basis,
            Kind::Rev(ax) => {
                self.angle = self.new_angle;
                self.basis = rot(self.angle, ax);
            }
            Kind::Elbow(ax) => {
                (self.angle, self.twist) = (self.new_angle, self.new_twist);
                (self.sin_t, self.cos_t) = (self.twist.sin(), self.twist.cos());
                self.basis = mm(&rot(self.angle, ax), &rot_sc(self.sin_t, self.cos_t, 1));
            }
            Kind::Trans => self.trans = self.new_trans,
            Kind::Null => {}
        }
    }
}
