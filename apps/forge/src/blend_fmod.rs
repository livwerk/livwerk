use crate::blend::View;
use crate::blend_anim::Curve;
use engine_api::ApiError;

pub enum Kind {
    Generator { coef: Vec<f32>, order: i64, mode: i64, additive: bool },
    Cycles { before: i64, after: i64, n_before: i64, n_after: i64 },
    Limits { rect: [f32; 4], flag: i64 },
    Stepped { step: f32, offset: f32, start: f32, end: f32, flag: i64 },
    Other,
}

pub struct FMod {
    pub kind: Kind,
    pub flag: i64,
    pub influence: f32,
    pub range: [f32; 4],
}

pub fn read(f: &View) -> Result<Vec<FMod>, ApiError> {
    let b = f.b;
    let mut out = Vec::new();
    for m in f.list("modifiers", "FModifier", 4096)? {
        let dp = m.ptr("data")?;
        let kind = match m.int("type")? {
            1 => b.view_as(dp, "FMod_Generator")?.map(|d| -> Result<Kind, ApiError> {
                let n = d.int("arraysize")?.clamp(0, 4096) as usize;
                let mut coef = Vec::with_capacity(n);
                if let Some(k) = b.block_at(d.ptr("coefficients")?) {
                    for i in 0..n.min(k.len / 4) {
                        coef.push(b.f32_at(k.start + 4 * i)?);
                    }
                }
                Ok(Kind::Generator { coef, order: d.int("poly_order")?, mode: d.int("mode")?, additive: d.int("flag")? & 1 != 0 })
            }),
            4 => b.view_as(dp, "FMod_Cycles")?.map(|d| Ok(Kind::Cycles { before: d.int("before_mode")?, after: d.int("after_mode")?, n_before: d.int("before_cycles")?, n_after: d.int("after_cycles")? })),
            8 => b.view_as(dp, "FMod_Limits")?.map(|d| {
                let r = d.sub("rect")?;
                Ok(Kind::Limits { rect: [r.f32("xmin")?, r.f32("xmax")?, r.f32("ymin")?, r.f32("ymax")?], flag: d.int("flag")? })
            }),
            9 => b.view_as(dp, "FMod_Stepped")?.map(|d| Ok(Kind::Stepped { step: d.f32("step_size")?, offset: d.f32("offset")?, start: d.f32("start_frame")?, end: d.f32("end_frame")?, flag: d.int("flag")? })),
            _ => None,
        };
        out.push(FMod { kind: kind.transpose()?.unwrap_or(Kind::Other), flag: m.int("flag")?, influence: m.f32("influence")?, range: [m.f32("sfra")?, m.f32("efra")?, m.f32("blendin")?, m.f32("blendout")?] });
    }
    Ok(out)
}

impl FMod {
    fn active(&self, t: f32) -> bool {
        (self.flag & (1 << 4) == 0 || (self.range[0] <= t && self.range[1] >= t)) && self.flag & ((1 << 0) | (1 << 3)) == 0
    }

    fn weight(&self, t: f32) -> f32 {
        let inf = if self.flag & (1 << 5) != 0 { self.influence } else { 1.0 };
        if self.flag & (1 << 4) != 0 {
            let [s, e, bin, bout] = self.range;
            if t < s || t > e {
                return 0.0;
            }
            if bin != 0.0 && t >= s && t <= s + bin {
                return inf * (t - s) / bin;
            }
            if bout != 0.0 && t <= e && t >= e - bout {
                return inf * (t - e) / -bout;
            }
        }
        inf
    }
}

impl Curve {
    pub fn eval(&self, t: f32) -> f32 {
        self.eval_ex(t, 0.0)
    }

    pub fn eval_ex(&self, t: f32, start: f32) -> f32 {
        let has_keys = !self.keys.is_empty() || !self.samples.is_empty();
        let mods: &[FMod] = if self.flag & (1 << 6) != 0 { &[] } else { &self.fmods };
        let (mut time, mut cyc) = (t, 0f32);
        for m in mods.iter().rev() {
            if !m.active(time) {
                continue;
            }
            let new = match &m.kind {
                Kind::Cycles { before, after, n_before, n_after } => self.cycle_time(time, *before, *after, *n_before, *n_after, &mut cyc),
                Kind::Limits { rect, flag } => {
                    if flag & 1 != 0 && time < rect[0] { rect[0] } else if flag & 2 != 0 && time > rect[1] { rect[1] } else { time }
                }
                Kind::Stepped { step, offset, start, end, flag } => {
                    if (flag & 1 != 0 && time < *start) || (flag & 2 != 0 && time > *end) { time } else { (((time - offset) / step) as i32) as f32 * step + offset }
                }
                _ => continue,
            };
            let w = m.weight(time);
            time = w * new + (1.0 - w) * time;
        }
        let mut val = if has_keys { self.eval_keys(time) } else { start };
        for m in mods {
            if !m.active(time) {
                continue;
            }
            let new = match &m.kind {
                Kind::Generator { coef, order, mode, additive } => {
                    let g = if *mode == 0 {
                        let (mut p, mut s) = (1f32, 0f32);
                        for c in coef {
                            s += c * p;
                            p *= time;
                        }
                        s
                    } else {
                        coef.chunks(2).take((*order).max(0) as usize).filter(|c| c.len() == 2).fold(1f32, |acc, c| acc * (c[0] * time + c[1]))
                    };
                    if *order == 0 { val } else if *additive { val + g } else { g }
                }
                Kind::Cycles { .. } => val + cyc,
                Kind::Limits { rect, flag } => {
                    let mut v = val;
                    if flag & 4 != 0 && v < rect[2] {
                        v = rect[2];
                    }
                    if flag & 8 != 0 && v > rect[3] {
                        v = rect[3];
                    }
                    v
                }
                _ => continue,
            };
            let w = m.weight(time);
            val = w * new + (1.0 - w) * val;
        }
        if self.flag & (1 << 11) != 0 { (val + 0.5).floor() } else { val }
    }

    fn cycle_time(&self, t: f32, before: i64, after: i64, n_before: i64, n_after: i64, cyc: &mut f32) -> f32 {
        *cyc = 0.0;
        let (first, last) = match (self.keys.first(), self.keys.last(), self.samples.first(), self.samples.last()) {
            (Some(a), Some(z), _, _) => (a.p, z.p),
            (_, _, Some(a), Some(z)) => (*a, *z),
            _ => return t,
        };
        let (side, mode, cycles, ofs) = if t < first[0] && before != 0 {
            (-1.0f64, before, n_before, first[0])
        } else if t > last[0] && after != 0 {
            (1.0, after, n_after, last[0])
        } else {
            return t;
        };
        let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
        if dx == 0.0 {
            return t;
        }
        let cycle = side * (t as f64 - ofs as f64) / dx as f64;
        let cyct = (t - ofs) % dx;
        if cycles != 0 && cycle > cycles as f64 {
            return t;
        }
        if mode == 2 {
            *cyc = (if side < 0.0 { ((t - ofs) / dx).floor() } else { ((t - ofs) / dx).ceil() }) * dy;
        }
        let mut out = if cyct == 0.0 {
            let flip = mode == 3 && (cycle as i32) % 2 != 0;
            if (side > 0.0) != flip { last[0] } else { first[0] }
        } else if mode == 3 && ((cycle + 1.0) as i32) % 2 != 0 {
            if side < 0.0 { first[0] - cyct } else { last[0] - cyct }
        } else {
            first[0] + cyct
        };
        if out < first[0] {
            out += dx;
        }
        out
    }
}
