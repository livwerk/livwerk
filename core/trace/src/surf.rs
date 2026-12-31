use crate::mat::Mat;
use crate::scene::{Scene, Surf};
use crate::tex::sample;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub fn frame(p: &[V3; 3], uv: &[V2; 3], n: V3) -> Option<(V3, V3)> {
    let (dp1, dp2) = (sub(p[1], p[0]), sub(p[2], p[0]));
    let (a, b) = ([uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]], [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]]);
    let det = a[0] * b[1] - b[0] * a[1];
    if det.abs() < 1e-20 {
        return None;
    }
    let t = sub(mul(dp1, b[1] / det), mul(dp2, a[1] / det));
    let bv = sub(mul(dp2, a[0] / det), mul(dp1, b[0] / det));
    let (t, bv) = (madd(t, n, -dot(t, n)), madd(bv, n, -dot(bv, n)));
    if len(t) < 1e-20 || len(bv) < 1e-20 {
        return None;
    }
    Some((norm(t), norm(bv)))
}

pub fn fiber(s: &Surf, d: V3, h: f32) -> Option<V3> {
    let (_, t) = frame(&s.tp, &s.tuv, s.n)?;
    let v = mul(d, -1.0);
    let w = madd(v, t, -dot(v, t));
    let l = len(w);
    if l < 1e-4 {
        return None;
    }
    let w = mul(w, 1.0 / l);
    Some(norm(add(mul(w, fm::sqrtf((1.0 - h * h).max(0.0))), mul(cross(t, w), h))))
}

pub fn bump(n: V3, fr: (V3, V3), texel: [f32; 4], strength: f32) -> V3 {
    let (x, y) = (texel[0] * 2.0 - 1.0, texel[1] * 2.0 - 1.0);
    let o = sub(mul(fr.0, x), mul(fr.1, y));
    let z = fm::sqrtf((1.0 - dot(o, o)).max(0.0));
    norm_or(add(mul(n, z), mul(o, strength)), n)
}

impl Scene {
    pub fn mat(&self, s: &Surf) -> &Mat {
        &self.mats[s.mat]
    }

    fn tex(&self, t: Option<u32>, uv: V2) -> Option<[f32; 4]> {
        t.map(|i| sample(self.texs[i as usize].as_ref(), uv))
    }

    pub fn shading_normal(&self, s: &Surf) -> V3 {
        let m = self.mat(s);
        let Some(texel) = self.tex(m.normal_tex.filter(|_| self.bump && m.normal != 0.0), s.uv) else { return s.n };
        match frame(&s.tp, &s.tuv, s.n) {
            Some(fr) => bump(s.n, fr, texel, m.normal),
            None => s.n,
        }
    }

    pub fn coat_normal(&self, s: &Surf, n: V3, ng: V3, d: V3) -> V3 {
        let k = self.mat(s).coat_even;
        if k <= 0.0 {
            return n;
        }
        norm_or(lerp(n, facing(s.n, ng, d), k.min(1.0)), n)
    }

    pub fn across(&self, s: &Surf, n: V3) -> Option<V3> {
        let m = self.mat(s);
        if m.aniso <= 0.0 {
            return None;
        }
        let (t, b) = frame(&s.tp, &s.tuv, n)?;
        let own = self.tex(m.data_tex, s.uv).filter(|_| m.aniso_map).map_or(0.0, |t| fm::acosf((t[1] * 2.0 - 1.0).clamp(-1.0, 1.0)));
        let a = own + m.aniso_turn;
        let side = add(mul(t, fm::cosf(a)), mul(b, fm::sinf(a)));
        let side = madd(side, n, -dot(side, n));
        (len(side) > 1e-6).then(|| norm(side))
    }

    pub fn base(&self, s: &Surf) -> [f32; 4] {
        let m = self.mat(s);
        let t = self.tex(m.base_tex, s.uv).unwrap_or([1.0; 4]);
        let mut c: [f32; 4] = core::array::from_fn(|k| t[k] * m.base[k] * s.col[k] * if k < 3 { s.tint[k] * m.tint[k] } else { 1.0 });
        for l in &m.layers {
            let k = l.at_n(s.p, s.n) * l.mix;
            for i in 0..3 {
                c[i] += (l.color[i] - c[i]) * k;
            }
        }
        c
    }

    pub fn emit(&self, s: &Surf, base: [f32; 4]) -> V3 {
        let m = self.mat(s);
        let mut e = [0f32; 3];
        if m.emit_rgb.iter().any(|x| *x > 0.0) {
            let t = self.tex(m.emit_tex, s.uv).unwrap_or([1.0; 4]);
            e = [m.emit_rgb[0] * t[0], m.emit_rgb[1] * t[1], m.emit_rgb[2] * t[2]];
        } else if m.emit > 0.0 {
            e = mul([base[0], base[1], base[2]], m.emit);
        }
        for l in m.layers.iter().filter(|l| l.emit > 0.0) {
            e = madd(e, l.color, l.at_n(s.p, s.n) * l.emit);
        }
        e
    }

    pub fn rough_metal_coat(&self, s: &Surf) -> (f32, f32, f32) {
        let m = self.mat(s);
        let d = self.tex(m.data_tex, s.uv);
        let (mut r, mut mt) = match d {
            Some(t) => (m.rough + (t[0] - m.rough) * m.rough_map, m.metal * t[3]),
            None => (m.rough, m.metal),
        };
        let coat = m.coat * d.map_or(1.0, |t| 1.0 + (t[1] - 1.0) * m.coat_map);
        for l in &m.layers {
            let k = l.at_n(s.p, s.n) * l.mix;
            if l.rough >= 0.0 {
                r += (l.rough - r) * k;
            }
            if l.metal >= 0.0 {
                mt += (l.metal - mt) * k;
            }
        }
        (r.clamp(0.02, 1.0), mt.clamp(0.0, 1.0), coat.clamp(0.0, 1.0))
    }
}

pub(crate) fn facing(n: V3, ng: V3, d: V3) -> V3 {
    let m = if dot(n, ng) < 0.0 { mul(n, -1.0) } else { n };
    let over = dot(m, d) + 0.01;
    if over > 0.0 { norm_or(madd(m, d, -over), ng) } else { m }
}
