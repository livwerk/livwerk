use crate::args;
use crate::ik::{self, arc};
use crate::mixer::ease;
use crate::q;
use crate::reel_skin::Rows;
use crate::rig::{Bone, Local, Rig};
use crate::stage::Stage;
use engine_api::{ApiError, Value};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Span {
    pub at: f32,
    last: f32,
    fade: [f32; 2],
    ease: String,
}

impl Span {
    pub fn read(x: &Value) -> Span {
        let fade = args::floats(x, "fade");
        let last = if x["hold"] == true { f32::INFINITY } else { args::f(x, "end", f32::INFINITY) + args::f(x, "hold", 0.0) };
        Span { at: args::f(x, "at", 0.0), last, fade: [fade.first().copied().unwrap_or(0.0), fade.get(1).copied().unwrap_or(0.0)], ease: args::s(x, "ease", "inout").to_string() }
    }

    pub fn power(&self, t: f32) -> f32 {
        if t < self.at {
            return 0.0;
        }
        let into = if self.fade[0] > 0.0 { ease(&self.ease, (t - self.at) / self.fade[0]) } else { 1.0 };
        let out = if t <= self.last { 1.0 } else if self.fade[1] > 0.0 { 1.0 - ease("inout", (t - self.last) / self.fade[1]) } else { 0.0 };
        into * out
    }
}

enum What {
    Reach { chain: Vec<usize>, grip: V3, pull: f32, root: Option<usize>, pole: Option<V3>, bow: bool },
    Look { bones: Vec<(usize, f32)>, most: f32, front: V3 },
}

pub struct Goal {
    pub rig: String,
    span: Span,
    rows: Rows,
    what: What,
    body: Rig,
}

fn bone(rig: &Rig, name: &str) -> Result<usize, ApiError> {
    rig.find(name).ok_or_else(|| ApiError::not_found(format!("No bone named {name}")))
}

fn with_tip(rig: &Rig, end: usize) -> Rig {
    let (mut out, rest) = (rig.clone(), rig.rest_world());
    let t = rest[end].inverse().unwrap_or(Xf::ID).point(rig.bones[end].tail);
    out.bones.push(Bone { name: "~tip".into(), parent: end as i32, t, r: q::QID, s: [1.0; 3], tail: rig.bones[end].tail });
    out
}

impl Goal {
    pub fn read(st: &Stage, x: &Value) -> Result<Goal, ApiError> {
        let name = args::s(x, "rig", "").to_string();
        let rig = st.rig(&name)?;
        let mut body = rig.clone();
        let what = if x["kind"] == "look" {
            let bones = x["bones"].as_array().into_iter().flatten().map(|b| Ok((bone(rig, b[0].as_str().unwrap_or_default())?, b[1].as_f64().unwrap_or(1.0) as f32))).collect::<Result<_, ApiError>>()?;
            What::Look { bones, most: args::f(x, "most", 75.0), front: args::v3(x, "front", Z)? }
        } else {
            let end = bone(rig, args::s(x, "bone", ""))?;
            let tip = args::b(x, "tip", false);
            let mut chain = if x["chain"].is_array() { args::strs(x, "chain").iter().map(|n| bone(rig, n)).collect::<Result<Vec<_>, _>>()? } else { ik::chain_of(rig, end, args::u(x, "bones", 2) as usize) };
            if tip {
                body = with_tip(rig, end);
                chain.push(rig.bones.len());
            }
            let root = match x["root"].as_str() { Some(r) => Some(bone(rig, r)?), None => None };
            let grip = if tip || x["grip"] == false { [0.0; 3] } else { rig.rest_world()[end].inverse().unwrap_or(Xf::ID).point(rig.bones[end].tail) };
            What::Reach { chain, grip, pull: args::f(x, "pull", 0.0), root, pole: if x["pole"].is_array() { Some(args::v3(x, "pole", Y)?) } else { None }, bow: args::b(x, "bow", false) }
        };
        Ok(Goal { rig: name, span: Span::read(x), rows: Rows::read(x), what, body })
    }

    fn aim(&self, t: f32) -> V3 {
        self.rows.rgb("p", t).unwrap_or([0.0; 3])
    }

    fn need(&self, local: &[Local], t: f32) -> Option<(usize, V3)> {
        let What::Reach { chain, pull, root: Some(root), .. } = &self.what else { return None };
        let w = self.span.power(t) * pull;
        if w <= 0.0 {
            return None;
        }
        let l = self.grown(local);
        let at = self.body.world(&l);
        let long: f32 = chain.windows(2).map(|p| dist(at[p[0]].t, at[p[1]].t)).sum();
        let way = sub(self.goal(&at, t), at[chain[0]].t);
        let over = len(way) - long * 0.985;
        (over > 0.0).then(|| (*root, mul(norm(way), over * w)))
    }

    fn goal(&self, at: &[Xf], t: f32) -> V3 {
        let What::Reach { chain, grip, .. } = &self.what else { return [0.0; 3] };
        sub(self.aim(t), at[chain[chain.len() - 1]].dir(*grip))
    }

    fn grown(&self, local: &[Local]) -> Vec<Local> {
        local.iter().copied().chain(self.body.bones[local.len()..].iter().map(|b| (b.t, b.r, b.s))).collect()
    }

    fn solve(&self, local: &mut Vec<Local>, t: f32) {
        let w = self.span.power(t);
        if w <= 0.0 {
            return;
        }
        let n = local.len();
        match &self.what {
            What::Reach { chain, pole, bow, .. } => {
                let mut l = self.grown(local);
                let at = self.body.world(&l);
                let end = at[chain[chain.len() - 1]].t;
                let to = lerp(end, self.goal(&at, t), if *bow { 1.0 } else { w });
                let (a, c) = (at[chain[0]].t, end);
                let knee = at[chain[chain.len() / 2]].t;
                let span = sub(c, a);
                let off = sub(sub(knee, a), mul(span, dot(sub(knee, a), span) / dot(span, span).max(1e-9)));
                let hint = pole.map(|p| add(knee, mul(norm_or(p, Z), len(span)))).or_else(|| (len(off) > len(span) * 0.03).then(|| add(knee, mul(norm(off), len(span)))));
                ik::reach(&self.body, &mut l, chain, to, hint, true);
                l.truncate(n);
                if *bow {
                    local.iter_mut().zip(&l).for_each(|(a, b)| a.1 = q::slerp(a.1, b.1, w));
                } else {
                    *local = l;
                }
            }
            What::Look { bones, most, front } => {
                let rest = self.body.rest_world();
                let lead = |at: &[Xf], b: usize| norm_or(at[b].mul(rest[b].inverse().unwrap_or(Xf::ID)).dir(*front), Z);
                let Some(last) = bones.last().map(|b| b.0) else { return };
                let at = self.body.world(local);
                let up = self.body.bones[bones[0].0].parent;
                let base = if up >= 0 { lead(&at, up as usize) } else { *front };
                let eye = lerp(at[last].t, at[last].mul(rest[last].inverse().unwrap_or(Xf::ID)).point(self.body.bones[last].tail), 0.5);
                let want = norm_or(sub(self.aim(t), eye), base);
                let tall = if up >= 0 { norm_or(at[up as usize].mul(rest[up as usize].inverse().unwrap_or(Xf::ID)).dir(Y), Y) } else { Y };
                let tall = norm_or(sub(tall, mul(base, dot(tall, base))), Y);
                let side = cross(tall, base);
                let split = |d: V3| (fm::atan2f(dot(d, side), dot(d, base)).to_degrees(), fm::asinf(dot(d, tall).clamp(-1.0, 1.0)).to_degrees());
                let (yaw, pitch) = split(want);
                let (yaw, pitch) = (yaw.clamp(-most, *most), pitch.clamp(-most * 0.5, most * 0.5));
                let mut left: f32 = bones.iter().map(|b| b.1).sum();
                for (b, share) in bones {
                    let at = self.body.world(local);
                    let now = lead(&at, *b);
                    let (y, p) = split(now);
                    let k = w * (share / left.max(1e-6)).min(1.0);
                    let flat = norm_or(cross(tall, now), side);
                    ik::turn(&self.body, local, &at, *b, q::mul(q::axis_angle(tall, (yaw - y) * k), q::axis_angle(flat, (p - pitch) * k)));
                    left -= share;
                }
            }
        }
    }
}

pub fn settle(goals: &[&Goal], rig: &Rig, local: &mut Vec<Local>, t: f32) {
    let shifts: Vec<(usize, V3)> = goals.iter().filter_map(|g| g.need(local, t)).collect();
    if let Some((root, _)) = shifts.first() {
        let most = shifts.iter().filter(|s| s.0 == *root).fold([0.0; 3], |a: V3, s| if len(s.1) > len(a) { s.1 } else { a });
        let p = rig.bones[*root].parent;
        let back = if p >= 0 { rig.world(local)[p as usize].inverse().unwrap_or(Xf::ID) } else { Xf::ID };
        local[*root].0 = add(local[*root].0, back.dir(most));
    }
    goals.iter().for_each(|g| g.solve(local, t));
}

pub struct Spring {
    pub rig: String,
    bones: Vec<usize>,
    beat: f32,
    damp: f32,
    most: f32,
    weight: f32,
    moves: Rows,
}

const TAPS: usize = 28;

impl Spring {
    pub fn read(st: &Stage, x: &Value) -> Result<Spring, ApiError> {
        let name = args::s(x, "rig", "").to_string();
        let rig = st.rig(&name)?;
        let bones = args::strs(x, "bones").iter().map(|b| bone(rig, b)).collect::<Result<_, _>>()?;
        Ok(Spring { rig: name, bones, beat: args::f(x, "beat", 2.5).clamp(0.2, 30.0), damp: args::f(x, "damp", 0.35).clamp(0.05, 0.99), most: args::f(x, "most", 60.0), weight: args::f(x, "weight", 1.0), moves: Rows::read(x) })
    }

    fn home(&self, t: f32) -> Xf {
        self.moves.at("m", t).filter(|m| m.len() == 12).map_or(Xf::ID, |m| Xf { x: [m[0], m[1], m[2]], y: [m[3], m[4], m[5]], z: [m[6], m[7], m[8]], t: [m[9], m[10], m[11]] })
    }

    pub fn sway(&self, rig: &Rig, local: &mut [Local], t: f32, pose: &dyn Fn(f32) -> Result<Vec<Local>, ApiError>) -> Result<(), ApiError> {
        let w = 2.0 * fm::PIF * self.beat;
        let (fade, ring) = (self.damp * w, w * fm::sqrtf(1.0 - self.damp * self.damp));
        let reach = 5.0 / fade;
        let rest = rig.rest_world();
        let tips = |local: &[Local], home: Xf| -> Vec<V3> {
            let at = rig.world(local);
            self.bones.iter().map(|b| home.point(at[*b].mul(rest[*b].inverse().unwrap_or(Xf::ID)).point(rig.bones[*b].tail))).collect()
        };
        let home = self.home(t);
        let now = tips(local, home);
        let (mut sum, mut total) = (vec![[0.0f32; 3]; now.len()], 0.0);
        for k in 0..TAPS {
            let u = (k as f32 + 0.5) / TAPS as f32 * reach;
            let g = fm::expf(-fade * u) * fm::sinf(ring * u);
            let past = (t - u).max(0.0);
            let old = tips(&pose(past)?, self.home(past));
            sum.iter_mut().zip(old).for_each(|(s, p)| *s = madd(*s, p, g));
            total += g;
        }
        let back = home.inverse().unwrap_or(Xf::ID);
        let mut before = [0.0; 3];
        for (k, b) in self.bones.iter().enumerate() {
            let at = rig.world(local);
            let lag = mul(back.dir(sub(mul(sum[k], 1.0 / total), now[k])), self.weight);
            let joint = at[*b].t;
            let tip = at[*b].mul(rest[*b].inverse().unwrap_or(Xf::ID)).point(rig.bones[*b].tail);
            let (from, to) = (sub(tip, joint), sub(add(tip, sub(lag, before)), joint));
            let r = arc(from, to);
            let wide = 2.0 * fm::acosf(r[3].abs().min(1.0)).to_degrees();
            let r = if wide > self.most { q::slerp(q::QID, r, self.most / wide) } else { r };
            ik::turn(rig, local, &at, *b, r);
            before = lag;
        }
        Ok(())
    }
}
