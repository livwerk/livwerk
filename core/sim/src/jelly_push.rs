use super::Jelly;
use crate::body::Body;
use engine_core_base::fm;
use engine_core_mesh::v::*;

impl Jelly {
    pub fn nudge(&mut self, who: [(u32, f32); 3], push: V3) {
        for (k, s) in who {
            for (i, w) in &self.skin[k as usize] {
                let i = *i as usize;
                self.press[i] = madd(self.press[i], push, s * w * self.w[i]);
            }
        }
    }

    pub fn yield_now(&mut self) {
        let (mut left, mut all) = ([0f32; 3], 0f32);
        for i in 0..self.v.len() {
            let (by, mass) = (std::mem::take(&mut self.press[i]), 1.0 / self.w[i]);
            let k = (0.1 / len(by).max(1e-9)).min(1.0);
            all += mass;
            left = madd(left, by, (1.0 - k) * mass);
            if !self.held[i] {
                self.v[i] = madd(self.v[i], by, k);
            }
        }
        if left != [0.0; 3] {
            let by = mul(left, 1.0 / all);
            let by = mul(by, (0.3 / len(by)).min(1.0));
            (0..self.v.len()).filter(|i| !self.held[*i]).for_each(|i| self.v[i] = add(self.v[i], by));
        }
    }

    pub(super) fn lift(&mut self, sums: &[(f32, V3, V3)], whose: &[Option<usize>], bodies: &mut [Body], start: &[Xf]) {
        if self.kick.or(self.bounce).is_none() {
            return;
        }
        if let Some(give) = self.bounce {
            let (pace, [was, hit]) = (self.pace()[1], self.fall);
            let down = sums.iter().enumerate().any(|(w, s)| s.0 > 0.0 && whose.get(w).copied().flatten().is_none());
            self.fall = match (down, hit > 0.0) {
                (true, false) => [pace, (-was).max(0.0)],
                (true, true) if pace.abs() < 0.03 => [pace, 0.0],
                (false, true) => {
                    self.v.iter_mut().for_each(|v| v[1] += give * hit - pace);
                    [give * hit, 0.0]
                }
                _ => [pace, hit],
            };
        }
        for (w, k) in whose.iter().enumerate().filter_map(|(w, k)| Some((w, (*k)?))) {
            let [low, top, high] = self.deep[w];
            let b = &mut bodies[k];
            let y = b.middle(&b.pose)[1];
            if top == 0.0 && low == 0.0 {
                if sums[w].0 > 0.0 && b.v[1] < -0.3 {
                    let fast = b.start.0[1] * self.bounce.unwrap_or(0.0);
                    self.deep[w] = [y, b.middle(&start[k])[1], self.kick.unwrap_or(fast * fast / 19.62)];
                }
                continue;
            }
            if y < low {
                self.deep[w][0] = y;
            } else if b.v[1] > 0.0 && top - low > 1e-4 {
                let part = ((y - low) / (top - low)).clamp(0.0, 1.0);
                let full = fm::sqrtf(2.0 * 9.81 * (high - (y - top).max(0.0)).max(0.0));
                let pace = if part < 1.0 { full * fm::sqrtf(part) } else { full };
                b.v[1] = if self.kick.is_none() { b.v[1].min(pace.max(0.06)) } else if part < 1.0 { b.v[1].max(pace) } else { pace };
                if part >= 1.0 && sums[w].0 <= 0.0 {
                    self.deep[w] = [0.0; 3];
                }
            }
        }
    }
}
