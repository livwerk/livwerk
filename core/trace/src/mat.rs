use engine_core_mesh::v::*;

pub const LAYERS: usize = 3;
pub const PATTERN_KINDS: [&str; 6] = ["fbm", "cells", "veins", "bands", "up", "height"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alpha {
    Opaque,
    Mask(f32),
    Blend,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub kind: u32,
    pub scale: f32,
    pub seed: u32,
    pub color: V3,
    pub mix: f32,
    pub emit: f32,
    pub lo: f32,
    pub hi: f32,
    pub rough: f32,
    pub metal: f32,
}

impl Layer {
    pub fn at_n(&self, p: V3, n: V3) -> f32 {
        let s = |x: f32| {
            let t = ((x - self.lo) / (self.hi - self.lo).max(1e-6)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        match self.kind {
            4 => s(n[1]),
            5 => s(p[1]),
            _ => self.at(p),
        }
    }

    pub fn at(&self, p: V3) -> f32 {
        use engine_core_mesh::noise;
        let q = [p[0] * self.scale, p[1] * self.scale, p[2] * self.scale];
        let k = match self.kind {
            1 => 1.0 - (noise::cells(q, self.seed).0 * 1.6).min(1.0),
            2 => {
                let v = noise::fbm(q, 4, 2.0, 0.5, self.seed).abs();
                (1.0 - v * 24.0).max(0.0)
            }
            3 => 0.5 + 0.5 * engine_core_base::fm::sinf(q[1] * 6.283_185_5 + 2.0 * noise::fbm(q, 3, 2.0, 0.5, self.seed)),
            _ => 0.5 + 0.5 * noise::fbm(q, 5, 2.0, 0.5, self.seed),
        };
        k.clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pool {
    pub scatter: V3,
    pub foam: f32,
    pub ripple: f32,
    pub level: f32,
    pub reach: f32,
    pub port: f32,
    pub way: f32,
    pub white: f32,
    pub strand: f32,
    pub thread: f32,
    pub veil: f32,
    pub crumb: f32,
    pub gloom: f32,
    pub rim: f32,
    pub span: f32,
}

#[derive(Clone, Debug)]
pub struct Mat {
    pub name: String,
    pub kind: String,
    pub base: [f32; 4],
    pub base_tex: Option<u32>,
    pub normal_tex: Option<u32>,
    pub data_tex: Option<u32>,
    pub emit_tex: Option<u32>,
    pub alpha: Alpha,
    pub two_sided: bool,
    pub hidden: bool,
    pub casts: bool,
    pub rough: f32,
    pub rough_map: f32,
    pub metal: f32,
    pub normal: f32,
    pub coat: f32,
    pub coat_rough: f32,
    pub coat_map: f32,
    pub coat_even: f32,
    pub aniso: f32,
    pub aniso_turn: f32,
    pub aniso_map: bool,
    pub sheen: V3,
    pub sheen_rough: f32,
    pub tint: V3,
    pub emit: f32,
    pub emit_rgb: V3,
    pub spec: f32,
    pub transmit: f32,
    pub ior: f32,
    pub sss: f32,
    pub sss_color: V3,
    pub sss_radius: f32,
    pub env_gain: f32,
    pub env_spec: f32,
    pub absorb: V3,
    pub thin: f32,
    pub tone: V3,
    pub shadow_sheer: f32,
    pub layers: Vec<Layer>,
    pub fiber: bool,
    pub sheer: bool,
    pub pool: Option<Pool>,
}

impl Default for Mat {
    fn default() -> Mat {
        Mat {
            name: String::new(),
            kind: "generic".into(),
            base: [0.8, 0.8, 0.8, 1.0],
            base_tex: None,
            normal_tex: None,
            data_tex: None,
            emit_tex: None,
            alpha: Alpha::Opaque,
            two_sided: false,
            hidden: false,
            casts: true,
            rough: 0.5,
            rough_map: 0.0,
            metal: 0.0,
            normal: 1.0,
            coat: 0.0,
            coat_rough: 0.1,
            coat_map: 0.0,
            coat_even: 0.0,
            aniso: 0.0,
            aniso_turn: 0.0,
            aniso_map: false,
            sheen: [0.0; 3],
            sheen_rough: 0.3,
            tint: [1.0; 3],
            emit: 0.0,
            emit_rgb: [0.0; 3],
            spec: 1.0,
            transmit: 0.0,
            ior: 1.5,
            sss: 0.0,
            sss_color: [1.0, 0.4, 0.25],
            sss_radius: 0.01,
            env_gain: 1.0,
            env_spec: 1.0,
            absorb: [0.0; 3],
            thin: 0.0,
            tone: [1.0; 3],
            shadow_sheer: 0.0,
            layers: Vec::new(),
            fiber: false,
            sheer: false,
            pool: None,
        }
    }
}

pub type Params<'a> = &'a dyn Fn(&str) -> Option<Vec<f32>>;

fn num(p: Params, name: &str, or: f32) -> f32 {
    p(name).and_then(|v| v.first().copied()).unwrap_or(or)
}

fn rgb(p: Params, name: &str, or: V3) -> V3 {
    p(name).filter(|v| v.len() >= 3).map_or(or, |v| [v[0], v[1], v[2]])
}

impl Mat {
    pub fn with_params(mut self, p: Params) -> Mat {
        let d = Mat::default();
        let skin = matches!(self.kind.as_str(), "skin" | "face");
        self.hidden = num(p, "draw.hide", 0.0) > 0.5;
        self.casts = num(p, "shadow.cast", 1.0) > 0.5;
        self.rough = num(p, "surf.rough", d.rough);
        self.rough_map = num(p, "surf.rough_map", 0.0);
        self.metal = num(p, "surf.metal", 0.0);
        self.normal = num(p, "surf.normal", 1.0);
        self.coat = num(p, "surf.coat", 0.0);
        self.coat_rough = num(p, "surf.coat_rough", d.coat_rough);
        self.coat_map = num(p, "surf.coat_map", 0.0);
        self.coat_even = num(p, "surf.coat_even", 0.0);
        self.aniso = num(p, "surf.aniso", 0.0);
        self.aniso_turn = rad(num(p, "surf.aniso_turn", 0.0));
        self.aniso_map = num(p, "surf.aniso_map", 0.0) > 0.5;
        self.sheen = rgb(p, "surf.sheen", [0.0; 3]);
        self.sheen_rough = num(p, "surf.sheen_rough", d.sheen_rough);
        self.tint = rgb(p, if skin { "skin.tint" } else { "surf.tint" }, [1.0; 3]);
        self.emit = num(p, "surf.emit", 0.0);
        self.emit_rgb = rgb(p, "surf.emit_rgb", [0.0; 3]);
        self.spec = num(p, "spec.strength", 1.0);
        self.transmit = num(p, "surf.transmit", 0.0);
        self.ior = num(p, "surf.ior", d.ior).max(1.0);
        if self.transmit > 0.0 {
            self.absorb = rgb(p, "surf.absorb", [0.0; 3]);
        }
        self.sss = (num(p, "surf.trans", 0.0) * 0.5).clamp(0.0, 1.0);
        self.sss_color = rgb(p, "surf.trans_color", d.sss_color);
        self.sss_radius = num(p, "surf.trans_radius", d.sss_radius).max(1e-5);
        self.env_gain = num(p, "env.gain", 1.0);
        self.env_spec = num(p, "env.spec", 1.0);
        self.shadow_sheer = num(p, "shadow.sheer", 0.0);
        if skin {
            self.sss = (0.5 * num(p, "skin.thin", 1.0)).clamp(0.0, 1.0);
            self.sss_color = rgb(p, "skin.scatter", [1.0, 0.35, 0.18]);
            self.sss_radius = 0.007;
            self.coat = num(p, "skin.coat", 1.0) * num(p, "skin.oil", 0.7);
            self.coat_rough = num(p, "skin.coat_rough", 0.18);
        }
        let cut = num(p, "hair.cut", 0.0);
        if cut > 0.0 && (self.kind == "hair" || matches!(self.alpha, Alpha::Mask(_))) {
            self.alpha = Alpha::Mask(cut);
        }
        if num(p, "blend.mode", 0.0) > 0.5 && self.alpha == Alpha::Opaque {
            self.alpha = Alpha::Blend;
        }
        if num(p, "water.on", 0.0) > 0.5 {
            (self.transmit, self.ior, self.alpha) = (1.0, 1.33, Alpha::Opaque);
            self.absorb = rgb(p, "water.absorb", [0.45, 0.09, 0.07]);
            self.base = [1.0, 1.0, 1.0, 1.0];
        }
        if self.transmit > 0.0 && self.alpha == Alpha::Blend {
            self.alpha = Alpha::Opaque;
        }
        let n = (num(p, "pat.n", 0.0) as usize).min(LAYERS);
        self.layers = (0..n)
            .map(|k| {
                let f = |what: &str, or: f32| num(p, &format!("pat{k}.{what}"), or);
                Layer {
                    kind: (f("kind", 0.0) as u32).min(5),
                    scale: f("scale", 4.0),
                    seed: f("seed", 1.0).max(0.0) as u32,
                    color: rgb(p, &format!("pat{k}.color"), [1.0, 0.8, 0.3]),
                    mix: f("mix", 1.0).clamp(0.0, 1.0),
                    emit: f("emit", 0.0).max(0.0),
                    lo: f("lo", 0.0),
                    hi: f("hi", 1.0),
                    rough: f("rough", -1.0),
                    metal: f("metal", -1.0),
                }
            })
            .collect();
        self
    }

    pub fn f0(&self) -> f32 {
        (0.04 * self.spec).clamp(0.0, 1.0)
    }
}
