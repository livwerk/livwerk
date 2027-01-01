use super::gbuf::Film;
use crate::args;
use engine_api::Value;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

pub struct Sheets<'a> {
    pub w: usize,
    pub h: usize,
    pub film: Option<&'a Film>,
    pub time: f32,
    pub seed: u32,
}

const KIT: &str = include_str!("kit.wgsl");

pub struct Bench<'a> {
    at: Sheets<'a>,
    shaders: &'a Value,
    made: BTreeMap<String, ([u32; 2], Vec<[f32; 4]>)>,
    pub told: Vec<String>,
}

fn v4(c: V3, w: f32) -> [f32; 4] {
    [c[0], c[1], c[2], w]
}

impl<'a> Bench<'a> {
    pub fn new(at: Sheets<'a>, shaders: &'a Value) -> Bench<'a> {
        Bench { at, shaders, made: BTreeMap::new(), told: Vec::new() }
    }

    fn input(&self, name: &str, color: &[V3]) -> Option<Vec<[f32; 4]>> {
        if name == "color" {
            return Some(color.iter().map(|c| v4(*c, 1.0)).collect());
        }
        let f = self.at.film?;
        let (aa, w) = (f.aa, f.w);
        let pick = |i: usize| (i / w * aa + aa / 2) * w * aa + i % w * aa + aa / 2;
        Some((0..f.w * f.h).map(|i| {
            let d = &f.dots[pick(i)];
            match name {
                "albedo" => v4(d.alb, d.metal),
                "normal" => v4(d.n, d.rough),
                "position" => v4(d.p, if d.id > 0 { 1.0 } else { 0.0 }),
                "depth" => [d.z, 0.0, 0.0, 0.0],
                "light" => [d.lit * dot(d.n, f.key).max(0.0), d.lit, dot(d.n, f.key), 0.0],
                "shade" => [f.shut[i], 0.0, 0.0, 0.0],
                _ => [d.id as f32, d.veil as f32, 0.0, 0.0],
            }
        }).collect())
    }

    fn source(&self, s: &Value, stage: &str, inputs: &[String]) -> String {
        let mut out = format!("{}\n", args::s(s, "code", ""));
        out.push_str(KIT);
        let names: Vec<&String> = s["params"].as_object().into_iter().flat_map(|m| m.keys()).collect();
        out.push_str(&format!("struct Params {{ {} }}\n@group(0) @binding(1) var<storage, read> livwerk_params: array<vec4f>;\nvar<private> params: Params;\n", if names.is_empty() { "none: f32".to_string() } else { names.iter().map(|n| format!("{n}: {}", if s["params"][*n]["value"].is_number() { "f32" } else { "vec3f" })).collect::<Vec<_>>().join(", ") }));
        let set: String = names.iter().enumerate().map(|(i, n)| format!("    params.{n} = livwerk_params[{i}].{};\n", if s["params"][*n]["value"].is_number() { "x" } else { "xyz" })).collect();
        for (i, n) in inputs.iter().enumerate() {
            let (w, h) = self.made.get(n).map_or((self.at.w as u32, self.at.h as u32), |m| (m.0[0], m.0[1]));
            let (kind, tail) = match n.as_str() { "depth" | "shade" => ("f32", ".x"), "light" => ("vec3f", ".xyz"), "id" => ("f32", ".x"), "color" | "albedo" | "normal" | "position" => ("vec3f", ".xyz"), _ => ("vec4f", "") };
            out.push_str(&format!("@group(0) @binding({}) var<storage, read> livwerk_{n}: array<vec4f>;\n", 4 + i));
            if self.made.contains_key(n) {
                out.push_str(&format!("fn {n}(uv: vec2f) -> vec4f {{\n    let p = fract(uv) * vec2f({w}.0, {h}.0);\n    let q = vec2u(p) % vec2u({w}u, {h}u);\n    return livwerk_{n}[q.y * {w}u + q.x];\n}}\n"));
            } else {
                out.push_str(&format!("fn {n}(at: vec2f) -> {kind} {{\n    let q = vec2u(clamp(at, vec2f(0.0), vec2f({w}.0 - 1.0, {h}.0 - 1.0)));\n    return livwerk_{n}[q.y * {w}u + q.x]{tail};\n}}\n"));
            }
        }
        let call = match stage {
            "compute" => "compute(at)".to_string(),
            "post" => "vec4f(post(vec2f(at) + 0.5), 1.0)".to_string(),
            _ => "vec4f(surface(livwerk_surface(vec2f(at) + 0.5)), 1.0)".to_string(),
        };
        if stage == "surface" {
            out.push_str("fn livwerk_surface(at: vec2f) -> Surface {\n    let i = u32(at.y) * u32(livwerk_frame.size.x) + u32(at.x);\n    let n = livwerk_normal[i];\n    let a = livwerk_albedo[i];\n    let l = livwerk_light[i];\n    let p = livwerk_position[i];\n    return Surface(at, a.xyz, n.xyz, p.xyz, normalize(livwerk_frame.eye.xyz - p.xyz), livwerk_frame.key.xyz, l.y, l.z, livwerk_shade[i].x, n.w, a.w, livwerk_color[i].xyz);\n}\n");
        }
        if stage == "compute" {
            out.push_str("@group(0) @binding(3) var<storage, read> livwerk_before: array<vec4f>;\nfn before(at: vec2i) -> vec4f {\n    let s = vec2i(livwerk_frame.size.xy);\n    let q = ((at % s) + s) % s;\n    return livwerk_before[q.y * s.x + q.x];\n}\nfn step() -> f32 { return livwerk_frame.turn.x; }\n");
        }
        out.push_str(&format!("@compute @workgroup_size(8, 8)\nfn livwerk_main(@builtin(global_invocation_id) g: vec3u) {{\n    let at = vec2u(g.x, g.y + u32(livwerk_frame.turn.y));\n    let s = vec2u(livwerk_frame.size.xy);\n    if (at.x >= s.x || at.y >= s.y) {{ return; }}\n{set}    livwerk_out[at.y * s.x + at.x] = {call};\n}}\n"));
        out
    }

    fn go(&mut self, name: &str, color: &[V3], extra: Option<&Value>) -> Result<Vec<[f32; 4]>, String> {
        let s = &self.shaders[name];
        let stage = args::s(s, "stage", "post").to_string();
        let mut inputs = args::strs(s, "inputs");
        if stage == "surface" {
            for n in ["albedo", "normal", "light", "position", "shade", "color"] {
                if !inputs.iter().any(|i| i == n) {
                    inputs.push(n.into());
                }
            }
        }
        if stage == "post" && !inputs.iter().any(|i| i == "color") {
            inputs.push("color".into());
        }
        for n in &inputs {
            if self.shaders[n].is_object() && !self.made.contains_key(n) {
                if n == name {
                    return Err("reads itself. Use before(at) inside a compute shader".into());
                }
                let size = args::floats(&self.shaders[n], "size");
                let got = self.go(n, color, None).map_err(|e| format!("needs {n}, which {e}"))?;
                self.made.insert(n.clone(), ([size[0] as u32, size[1] as u32], got));
            }
        }
        let code = self.source(s, &stage, &inputs);
        let size = if stage == "compute" { let z = args::floats(s, "size"); (z[0] as u32, z[1] as u32) } else { (self.at.w as u32, self.at.h as u32) };
        let held: Vec<Vec<[f32; 4]>> = inputs.iter().filter(|n| !self.made.contains_key(*n)).map(|n| self.input(n, color).ok_or(format!("reads {n}, which a path-traced picture does not provide"))).collect::<Result<_, _>>()?;
        let mut own = held.iter();
        let list: Vec<&[[f32; 4]]> = inputs.iter().map(|n| self.made.get(n).map(|m| m.1.as_slice()).or_else(|| own.next().map(Vec::as_slice)).unwrap_or(&[])).collect();
        let params: Vec<[f32; 4]> = s["params"].as_object().into_iter().flatten().map(|(k, d)| {
            let j = [extra.map(|e| &e[k]), Some(&s["set"][k]), Some(&d["value"])].into_iter().flatten().find(|v| !v.is_null()).unwrap_or(&Value::Null);
            j.as_f64().map_or_else(|| v4(super::cel::color(&engine_api::json!({"c": j}), "c", [0.0; 3]), 0.0), |x| [x as f32, 0.0, 0.0, 0.0])
        }).collect();
        let (key, eye) = self.at.film.map_or(([0.0, 1.0, 0.0], [0.0; 3]), |f| (f.key, f.cam.pos));
        let frame = [[size.0 as f32, size.1 as f32, self.at.time, self.at.seed as f32], v4(key, 0.0), v4(eye, 0.0), [0.0; 4]];
        crate::gpu::custom(&code, size, args::u(s, "steps", 1).clamp(1, 2000), frame, &params, &list, stage == "compute")
    }

    pub fn run(&mut self, c: &mut [V3], p: &Value) {
        let name = args::s(p, "shader", "").to_string();
        let s = &self.shaders[&name];
        let only = args::s(s, "stage", "post") == "surface";
        match self.go(&name, c, Some(p)) {
            Ok(v) => {
                let on = |i: usize| !only || self.at.film.is_none_or(|f| { let d = &f.dots[(i / f.w * f.aa + f.aa / 2) * f.w * f.aa + i % f.w * f.aa + f.aa / 2]; d.id > 0 && d.id != f.floor });
                for (i, (o, x)) in c.iter_mut().zip(v).enumerate() {
                    if on(i) {
                        *o = [x[0], x[1], x[2]].map(|k| k.clamp(0.0, 1.0));
                    }
                }
            }
            Err(e) => {
                let back = &s["fallback"];
                self.told.push(format!("shader {name} {e}. {}", if back.is_object() { format!("Used its fallback, the built-in pass {}", args::s(back, "pass", "?")) } else { "Skipped it, as its fallback says".into() }));
                if back.is_object() {
                    super::post::run(c, self.at.w, back, self.at.seed);
                }
            }
        }
    }
}
