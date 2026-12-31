use crate::model::{Channel, ChannelPath, Clip, Model, Skin, WeightTrack};
use glam::{Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Trs {
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
}

pub struct Pose {
    pub local: Vec<Trs>,
    pub world: Vec<Mat4>,
}

impl Pose {
    pub fn rest(model: &Model) -> Pose {
        let mut p = Pose { local: Vec::new(), world: vec![Mat4::IDENTITY; model.nodes.len()] };
        p.reset(model);
        p.update_world(model);
        p
    }

    pub fn reset(&mut self, model: &Model) {
        self.local.clear();
        self.local.extend(model.nodes.iter().map(|n| Trs { t: n.t, r: n.r, s: n.s }));
    }

    pub fn apply_clip(&mut self, clip: &Clip, t: f32) {
        let plan = &clip.plan;
        let mut spans = [(0usize, 0usize, 0f32); 8];
        let shared = plan.rep.len() <= spans.len() && plan.group.len() == clip.channels.len();
        if shared {
            for (g, r) in plan.rep.iter().enumerate() {
                spans[g] = span(&clip.channels[*r as usize], t);
            }
        }
        for (i, ch) in clip.channels.iter().enumerate() {
            let trs = &mut self.local[ch.node];
            if shared && let Some(v) = plan.fixed[i] {
                match ch.path {
                    ChannelPath::Translation => trs.t = Vec3::from(v),
                    _ => trs.s = Vec3::from(v),
                }
                continue;
            }
            let sp = if shared { spans[plan.group[i] as usize] } else { span(ch, t) };
            match ch.path {
                ChannelPath::Translation => trs.t = Vec3::from(sample3(ch, sp)),
                ChannelPath::Scale => trs.s = Vec3::from(sample3(ch, sp)),
                ChannelPath::Rotation => trs.r = sample_rot(ch, sp),
            }
        }
    }

    pub fn apply_clip_some(&mut self, clip: &Clip, t: f32, channels: &[u32]) {
        let plan = &clip.plan;
        let mut spans = [(0usize, 0usize, 0f32); 8];
        let shared = plan.rep.len() <= spans.len() && plan.group.len() == clip.channels.len();
        if shared {
            for (g, r) in plan.rep.iter().enumerate() {
                spans[g] = span(&clip.channels[*r as usize], t);
            }
        }
        for &i in channels {
            let (i, ch) = (i as usize, &clip.channels[i as usize]);
            let trs = &mut self.local[ch.node];
            let sp = if shared { spans[plan.group[i] as usize] } else { span(ch, t) };
            match ch.path {
                ChannelPath::Translation => trs.t = Vec3::from(sample3(ch, sp)),
                ChannelPath::Scale => trs.s = Vec3::from(sample3(ch, sp)),
                ChannelPath::Rotation => trs.r = sample_rot(ch, sp),
            }
        }
    }

    pub fn update_world(&mut self, model: &Model) {
        for &i in &model.order {
            let l = &self.local[i];
            let m = Mat4::from_scale_rotation_translation(l.s, l.r, l.t);
            let p = model.nodes[i].parent;
            self.world[i] = if p >= 0 { self.world[p as usize] * m } else { m };
        }
    }

    pub fn skin_matrices(&self, skin: &Skin, out: &mut Vec<[f32; 16]>) {
        out.clear();
        out.extend(skin.joints.iter().zip(&skin.inverse_bind).map(|(j, ibm)| (self.world[*j] * *ibm).to_cols_array()));
    }
}

fn span(ch: &Channel, t: f32) -> (usize, usize, f32) {
    span_of(&ch.times, ch.step, t)
}

fn span_of(times: &[f32], step: bool, t: f32) -> (usize, usize, f32) {
    let n = times.len();
    if n <= 1 || t <= times[0] {
        return (0, 0, 0.0);
    }
    if t >= times[n - 1] {
        return (n - 1, n - 1, 0.0);
    }
    let hi = times.partition_point(|k| *k <= t);
    let (a, b) = (hi - 1, hi);
    let d = times[b] - times[a];
    (a, b, if step || d <= 0.0 { 0.0 } else { (t - times[a]) / d })
}

impl WeightTrack {
    pub fn sample(&self, t: f32, out: &mut Vec<f32>) {
        out.clear();
        let n = self.names.len();
        if n == 0 || self.times.is_empty() || self.values.len() != self.times.len() * n {
            return;
        }
        let (a, b, k) = span_of(&self.times, self.step, t);
        let (va, vb) = (&self.values[a * n..a * n + n], &self.values[b * n..b * n + n]);
        out.extend(va.iter().zip(vb).map(|(x, y)| x + (y - x) * k));
    }
}

fn sample3(ch: &Channel, (a, b, k): (usize, usize, f32)) -> [f32; 3] {
    let (va, vb) = (&ch.values[a * 3..a * 3 + 3], &ch.values[b * 3..b * 3 + 3]);
    [va[0] + (vb[0] - va[0]) * k, va[1] + (vb[1] - va[1]) * k, va[2] + (vb[2] - va[2]) * k]
}

fn sample_rot(ch: &Channel, (a, b, k): (usize, usize, f32)) -> Quat {
    let q = |i: usize| Quat::from_xyzw(ch.values[i * 4], ch.values[i * 4 + 1], ch.values[i * 4 + 2], ch.values[i * 4 + 3]);
    if a == b || k == 0.0 { q(a).normalize() } else { q(a).slerp(q(b), k).normalize() }
}

pub fn wrap_time(t: f32, duration: f32, looping: bool) -> f32 {
    if duration <= 0.0 {
        0.0
    } else if looping {
        t.rem_euclid(duration)
    } else {
        t.clamp(0.0, duration)
    }
}
