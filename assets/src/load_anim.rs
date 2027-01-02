use crate::glb::Glb;
use crate::model::{Channel, ChannelPath, Clip, WeightTrack};
use serde_json::Value;

pub const CUBIC_MIN: usize = 4;
pub const CUBIC_HZ: f32 = 60.0;
pub const CUBIC_MAX: usize = 240;

fn idx(v: &Value) -> Option<usize> {
    v.as_u64().map(|x| x as usize)
}

pub fn cubic_dense(times: &[f32], v: &[f32], nc: usize, rot: bool) -> (Vec<f32>, Vec<f32>) {
    let key = |i: usize, part: usize| &v[i * 3 * nc + part * nc..i * 3 * nc + part * nc + nc];
    let (mut ts, mut out) = (Vec::new(), Vec::new());
    let mut push = |t: f32, x: &mut [f32]| {
        if rot {
            let l = x.iter().map(|c| c * c).sum::<f32>().sqrt();
            if l > 0.0 {
                x.iter_mut().for_each(|c| *c /= l);
            }
        }
        ts.push(t);
        out.extend_from_slice(x);
    };
    let mut x = vec![0f32; nc];
    for i in 0..times.len() {
        if i + 1 == times.len() {
            x.copy_from_slice(key(i, 1));
            push(times[i], &mut x);
            break;
        }
        let d = times[i + 1] - times[i];
        let m = if d > 0.0 { ((d * CUBIC_HZ).ceil() as usize).clamp(CUBIC_MIN, CUBIC_MAX) } else { 1 };
        let (p0, b0, p1, a1) = (key(i, 1), key(i, 2), key(i + 1, 1), key(i + 1, 0));
        for s in 0..m {
            let u = s as f32 / m as f32;
            let (u2, u3) = (u * u, u * u * u);
            let (h00, h10, h01, h11) = (2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, -2.0 * u3 + 3.0 * u2, u3 - u2);
            for c in 0..nc {
                x[c] = h00 * p0[c] + h10 * d * b0[c] + h01 * p1[c] + h11 * d * a1[c];
            }
            push(times[i] + u * d, &mut x);
        }
    }
    (ts, out)
}

fn track(g: &Glb, s: &Value, nc: Option<usize>, rot: bool, name: &str) -> Result<(Vec<f32>, Vec<f32>, bool), String> {
    let (_, times) = g.floats(idx(&s["input"]).ok_or("An animation sampler lacks input")?)?;
    let (comps, values) = g.floats(idx(&s["output"]).ok_or("An animation sampler lacks output")?)?;
    let nc = nc.unwrap_or(comps);
    let interp = s["interpolation"].as_str().unwrap_or("LINEAR");
    let per = if interp == "CUBICSPLINE" { nc * 3 } else { nc };
    if times.is_empty() || nc == 0 || values.len() != times.len() * per {
        return Err(format!("Animation {name}: keys and values differ in number"));
    }
    if interp == "CUBICSPLINE" {
        let (t, v) = cubic_dense(&times, &values, nc, rot);
        return Ok((t, v, false));
    }
    Ok((times, values, interp == "STEP"))
}

fn target_names(g: &Glb, node: usize) -> Vec<String> {
    let Some(mesh) = idx(&g.arr("nodes")[node]["mesh"]).and_then(|m| g.arr("meshes").get(m)) else { return Vec::new() };
    let n = mesh["primitives"][0]["targets"].as_array().map_or(0, |t| t.len());
    let names = mesh["extras"]["targetNames"].as_array();
    (0..n).map(|k| names.and_then(|a| a.get(k)).and_then(|v| v.as_str()).map(str::to_string).unwrap_or_else(|| format!("target{k}"))).collect()
}

pub fn clips(g: &Glb, node_count: usize) -> Result<Vec<Clip>, String> {
    let mut out = Vec::new();
    for (ai, a) in g.arr("animations").iter().enumerate() {
        let samplers = a["samplers"].as_array().map(|v| v.as_slice()).unwrap_or(&[]);
        let name = a["name"].as_str().map_or_else(|| format!("clip{ai}"), str::to_string);
        let (mut duration, mut channels, mut weights) = (0f32, Vec::new(), Vec::new());
        for ch in a["channels"].as_array().map(|v| v.as_slice()).unwrap_or(&[]) {
            let Some(node) = idx(&ch["target"]["node"]).filter(|n| *n < node_count) else { continue };
            let s = samplers.get(idx(&ch["sampler"]).unwrap_or(usize::MAX)).ok_or("The sampler of an animation channel is out of range")?;
            let path = match ch["target"]["path"].as_str() {
                Some("translation") => ChannelPath::Translation,
                Some("rotation") => ChannelPath::Rotation,
                Some("scale") => ChannelPath::Scale,
                Some("weights") => {
                    let names = target_names(g, node);
                    if names.is_empty() {
                        continue;
                    }
                    let (times, values, step) = track(g, s, Some(names.len()), false, &name)?;
                    duration = duration.max(*times.last().unwrap());
                    weights.push(WeightTrack { names, times, values, step });
                    continue;
                }
                _ => continue,
            };
            let (times, mut values, step) = track(g, s, None, path == ChannelPath::Rotation, &name)?;
            let nc = if path == ChannelPath::Rotation { 4 } else { 3 };
            if values.len() != times.len() * nc {
                return Err(format!("Animation {name}: keys and values differ in number"));
            }
            for v in values.chunks_exact_mut(nc) {
                match path {
                    ChannelPath::Translation => v[0] = -v[0],
                    ChannelPath::Rotation => (v[1], v[2]) = (-v[1], -v[2]),
                    ChannelPath::Scale => {}
                }
            }
            duration = duration.max(*times.last().unwrap());
            channels.push(Channel { node, path, times, values, step });
        }
        let mut clip = Clip::new(name, duration, channels);
        clip.weights = weights;
        out.push(clip);
    }
    Ok(out)
}
