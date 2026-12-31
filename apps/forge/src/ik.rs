use crate::clip::{Chan, Track};
use crate::q::{self, Q};
use crate::rig::{Local, Rig};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub fn conj(r: Q) -> Q {
    [-r[0], -r[1], -r[2], r[3]]
}

pub fn arc(a: V3, b: V3) -> Q {
    let (a, b) = (norm_or(a, Y), norm_or(b, Y));
    let d = dot(a, b);
    if d > 1.0 - 1e-7 {
        return q::QID;
    }
    if d < -1.0 + 1e-6 {
        return q::normalize([perp(a)[0], perp(a)[1], perp(a)[2], 0.0]);
    }
    let c = cross(a, b);
    q::normalize([c[0], c[1], c[2], 1.0 + d])
}

pub fn rot_of(m: Xf) -> Q {
    q::decompose(m).map(|x| x.1).unwrap_or_else(|| {
        let x = norm_or(m.x, X);
        let y = norm_or(sub(m.y, mul(x, dot(m.y, x))), Y);
        q::from_basis(x, y, cross(x, y))
    })
}

pub fn turn(rig: &Rig, local: &mut [Local], world: &[Xf], i: usize, r: Q) {
    let pw = if rig.bones[i].parent >= 0 { rot_of(world[rig.bones[i].parent as usize]) } else { q::QID };
    local[i].1 = q::normalize(q::mul(conj(pw), q::mul(r, q::mul(pw, local[i].1))));
}

pub fn chain_of(rig: &Rig, end: usize, n: usize) -> Vec<usize> {
    let mut c = vec![end];
    while c.len() <= n {
        let p = rig.bones[*c.last().unwrap()].parent;
        if p < 0 {
            break;
        }
        c.push(p as usize);
    }
    c.reverse();
    c
}

pub fn reach(rig: &Rig, local: &mut [Local], chain: &[usize], target: V3, pole: Option<V3>, keep_end: bool) -> f32 {
    if chain.len() < 2 {
        return 0.0;
    }
    let twist = |i: usize| {
        let n = rig.bones[i].name.to_ascii_lowercase();
        n.contains("roll") || n.contains("twist")
    };
    let real: Vec<usize> = chain.iter().enumerate().filter(|(k, b)| *k == 0 || *k + 1 == chain.len() || !twist(**b)).map(|(_, b)| *b).collect();
    let chain = &real[..];
    let end = *chain.last().unwrap();
    let end_rot = rot_of(rig.world(local)[end]);
    if chain.len() == 3 {
        let w = rig.world(local);
        let (a, b, c) = (w[chain[0]].t, w[chain[1]].t, w[chain[2]].t);
        let (l1, l2) = (dist(a, b), dist(b, c));
        let to = sub(target, a);
        let d = len(to).clamp(1e-6, (l1 + l2) * 0.9999);
        let dir = norm_or(to, sub(c, a));
        let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d).max(1e-12)).clamp(-1.0, 1.0);
        let sin_a = fm::sqrtf((1.0 - cos_a * cos_a).max(0.0));
        let hint = sub(pole.unwrap_or(b), a);
        let mut side = sub(hint, mul(dir, dot(hint, dir)));
        if len(side) < 1e-6 {
            side = perp(dir);
        }
        let side = norm(side);
        let b2 = add(a, add(mul(dir, l1 * cos_a), mul(side, l1 * sin_a)));
        turn(rig, local, &w, chain[0], arc(sub(b, a), sub(b2, a)));
        let w = rig.world(local);
        let (b, c) = (w[chain[1]].t, w[chain[2]].t);
        turn(rig, local, &w, chain[1], arc(sub(c, b), sub(target, b)));
    } else {
        for _ in 0..24 {
            for k in (0..chain.len() - 1).rev() {
                let w = rig.world(local);
                let (j, e) = (w[chain[k]].t, w[end].t);
                if dist(e, target) < 1e-5 {
                    break;
                }
                turn(rig, local, &w, chain[k], arc(sub(e, j), sub(target, j)));
            }
        }
    }
    if keep_end {
        let w = rig.world(local);
        let now = rot_of(w[end]);
        turn(rig, local, &w, end, q::mul(end_rot, conj(now)));
    }
    dist(rig.world(local)[end].t, target)
}

pub fn bake(rig: &Rig, times: &[f32], frames: &[Vec<Local>], bones: &[usize], root: Option<usize>) -> Vec<Track> {
    let mut out = Vec::new();
    for &b in bones {
        let mut vals = Vec::with_capacity(frames.len() * 4);
        let mut prev = q::QID;
        for (k, f) in frames.iter().enumerate() {
            let mut r = f[b].1;
            if k > 0 && r[0] * prev[0] + r[1] * prev[1] + r[2] * prev[2] + r[3] * prev[3] < 0.0 {
                r = [-r[0], -r[1], -r[2], -r[3]];
            }
            prev = r;
            vals.extend_from_slice(&r);
        }
        out.push(Track { bone: rig.bones[b].name.clone(), chan: Chan::R, times: times.to_vec(), vals, step: false });
    }
    if let Some(r) = root {
        out.push(Track { bone: rig.bones[r].name.clone(), chan: Chan::T, times: times.to_vec(), vals: frames.iter().flat_map(|f| f[r].0).collect(), step: false });
    }
    out
}

pub fn frame_times(duration: f32, fps: f32) -> Vec<f32> {
    let n = (duration * fps).round().max(1.0) as usize;
    (0..=n).map(|k| duration * k as f32 / n as f32).collect()
}

pub fn merge(into: &mut Vec<Track>, new: Vec<Track>) {
    for t in new {
        into.retain(|x| !(x.bone == t.bone && x.chan == t.chan));
        into.push(t);
    }
}
