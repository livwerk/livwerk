pub struct Font<'a> {
    d: &'a [u8],
    glyf: usize,
    loca: usize,
    hmtx: usize,
    cmap: (usize, u16),
    pub upem: f32,
    long_loca: bool,
    n_hm: usize,
    n_glyphs: usize,
}

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*d.get(o)?, *d.get(o + 1)?]))
}
fn i16_at(d: &[u8], o: usize) -> Option<i16> {
    u16_at(d, o).map(|x| x as i16)
}
fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*d.get(o)?, *d.get(o + 1)?, *d.get(o + 2)?, *d.get(o + 3)?]))
}

pub type Contour = Vec<(f32, f32, bool)>;

impl<'a> Font<'a> {
    pub fn parse(d: &'a [u8]) -> Result<Font<'a>, String> {
        let bad = || "Not a supported TrueType font. A .ttf with glyf outlines is required".to_string();
        let n = u16_at(d, 4).ok_or_else(bad)? as usize;
        let mut t = std::collections::HashMap::new();
        for i in 0..n {
            let r = 12 + i * 16;
            let tag = d.get(r..r + 4).ok_or_else(bad)?;
            t.insert(tag.to_vec(), u32_at(d, r + 8).ok_or_else(bad)? as usize);
        }
        let get = |s: &str| t.get(s.as_bytes()).copied().ok_or_else(|| format!("The font has no {s} table. TrueType with glyf outlines is required"));
        let (head, maxp, hhea, cmap) = (get("head")?, get("maxp")?, get("hhea")?, get("cmap")?);
        let nt = u16_at(d, cmap + 2).ok_or_else(bad)? as usize;
        let mut best: Option<(u8, usize, u16)> = None;
        for i in 0..nt {
            let r = cmap + 4 + i * 8;
            let (pid, eid, off) = (u16_at(d, r).ok_or_else(bad)?, u16_at(d, r + 2).ok_or_else(bad)?, u32_at(d, r + 4).ok_or_else(bad)? as usize);
            let fmt = u16_at(d, cmap + off).ok_or_else(bad)?;
            let rank = match (pid, eid, fmt) {
                (3, 10, 12) | (0, _, 12) => 3,
                (3, 1, 4) | (0, _, 4) => 2,
                _ => 0,
            };
            if rank > 0 && best.is_none_or(|b| rank > b.0) {
                best = Some((rank, cmap + off, fmt));
            }
        }
        let (_, co, cf) = best.ok_or_else(|| "The font has no supported character map (cmap 4 / 12)".to_string())?;
        Ok(Font {
            d,
            glyf: get("glyf")?,
            loca: get("loca")?,
            hmtx: get("hmtx")?,
            cmap: (co, cf),
            upem: u16_at(d, head + 18).ok_or_else(bad)?.max(1) as f32,
            long_loca: i16_at(d, head + 50).ok_or_else(bad)? != 0,
            n_hm: u16_at(d, hhea + 34).ok_or_else(bad)?.max(1) as usize,
            n_glyphs: u16_at(d, maxp + 4).ok_or_else(bad)? as usize,
        })
    }

    pub fn glyph(&self, c: char) -> u16 {
        self.lookup(c as u32).unwrap_or(0)
    }
    fn lookup(&self, c: u32) -> Option<u16> {
        let (o, f) = self.cmap;
        let d = self.d;
        if f == 12 {
            let n = u32_at(d, o + 12)? as usize;
            for i in 0..n {
                let g = o + 16 + i * 12;
                let (s, e, start) = (u32_at(d, g)?, u32_at(d, g + 4)?, u32_at(d, g + 8)?);
                if c >= s && c <= e {
                    return Some((start + c - s) as u16);
                }
            }
            return None;
        }
        if c > 0xffff {
            return None;
        }
        let seg = u16_at(d, o + 6)? as usize / 2;
        let (ends, starts) = (o + 14, o + 16 + seg * 2);
        let (deltas, ranges) = (starts + seg * 2, starts + seg * 4);
        for i in 0..seg {
            let end = u16_at(d, ends + i * 2)? as u32;
            if c > end {
                continue;
            }
            let start = u16_at(d, starts + i * 2)? as u32;
            if c < start {
                return None;
            }
            let delta = u16_at(d, deltas + i * 2)?;
            let ro = u16_at(d, ranges + i * 2)? as usize;
            if ro == 0 {
                return Some((c as u16).wrapping_add(delta));
            }
            let g = u16_at(d, ranges + i * 2 + ro + (c - start) as usize * 2)?;
            return Some(if g == 0 { 0 } else { g.wrapping_add(delta) });
        }
        None
    }

    pub fn advance(&self, g: u16) -> f32 {
        let i = (g as usize).min(self.n_hm - 1);
        u16_at(self.d, self.hmtx + i * 4).unwrap_or(0) as f32
    }

    fn range(&self, g: u16) -> Option<(usize, usize)> {
        let g = g as usize;
        if g >= self.n_glyphs {
            return None;
        }
        let (a, b) = if self.long_loca {
            (u32_at(self.d, self.loca + g * 4)? as usize, u32_at(self.d, self.loca + g * 4 + 4)? as usize)
        } else {
            (u16_at(self.d, self.loca + g * 2)? as usize * 2, u16_at(self.d, self.loca + g * 2 + 2)? as usize * 2)
        };
        (b > a).then_some((self.glyf + a, self.glyf + b))
    }

    pub fn outline(&self, g: u16) -> Vec<Contour> {
        let mut out = Vec::new();
        self.collect(g, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0, &mut out);
        out
    }

    fn collect(&self, g: u16, m: [f32; 6], depth: u32, out: &mut Vec<Contour>) -> Option<()> {
        if depth > 8 {
            return None;
        }
        let (s, _) = self.range(g)?;
        let d = self.d;
        let nc = i16_at(d, s)?;
        if nc >= 0 {
            let nc = nc as usize;
            let ends: Vec<usize> = (0..nc).map(|i| u16_at(d, s + 10 + i * 2).map(|x| x as usize)).collect::<Option<_>>()?;
            let np = ends.last().map_or(0, |e| e + 1);
            let mut o = s + 10 + nc * 2;
            o += 2 + u16_at(d, o)? as usize;
            let mut flags = Vec::with_capacity(np);
            while flags.len() < np {
                let f = *d.get(o)?;
                o += 1;
                flags.push(f);
                if f & 8 != 0 {
                    let r = *d.get(o)?;
                    o += 1;
                    for _ in 0..r {
                        flags.push(f);
                    }
                }
            }
            flags.truncate(np);
            let mut read = |short: u8, same: u8| -> Option<Vec<i32>> {
                let (mut v, mut acc) = (Vec::with_capacity(np), 0i32);
                for f in &flags {
                    if f & short != 0 {
                        let x = *d.get(o)? as i32;
                        o += 1;
                        acc += if f & same != 0 { x } else { -x };
                    } else if f & same == 0 {
                        acc += i16_at(d, o)? as i32;
                        o += 2;
                    }
                    v.push(acc);
                }
                Some(v)
            };
            let xs = read(2, 16)?;
            let ys = read(4, 32)?;
            let mut start = 0;
            for e in ends {
                let c: Contour = (start..=e.min(np.saturating_sub(1))).map(|i| {
                    let (x, y) = (xs[i] as f32, ys[i] as f32);
                    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5], flags[i] & 1 != 0)
                }).collect();
                if c.len() >= 2 {
                    out.push(c);
                }
                start = e + 1;
            }
            return Some(());
        }
        let mut o = s + 10;
        loop {
            let (fl, gi) = (u16_at(d, o)?, u16_at(d, o + 2)?);
            o += 4;
            let (dx, dy) = if fl & 1 != 0 {
                o += 4;
                (i16_at(d, o - 4)? as f32, i16_at(d, o - 2)? as f32)
            } else {
                o += 2;
                (*d.get(o - 2)? as i8 as f32, *d.get(o - 1)? as i8 as f32)
            };
            let f2 = |o: usize| i16_at(d, o).map(|x| x as f32 / 16384.0);
            let (mut a, mut b, mut c, mut dd) = (1.0, 0.0, 0.0, 1.0);
            if fl & 8 != 0 {
                a = f2(o)?;
                dd = a;
                o += 2;
            } else if fl & 0x40 != 0 {
                (a, dd) = (f2(o)?, f2(o + 2)?);
                o += 4;
            } else if fl & 0x80 != 0 {
                (a, b, c, dd) = (f2(o)?, f2(o + 2)?, f2(o + 4)?, f2(o + 6)?);
                o += 8;
            }
            let (dx, dy) = if fl & 2 != 0 { (dx, dy) } else { (0.0, 0.0) };
            let sub = [m[0] * a + m[2] * b, m[1] * a + m[3] * b, m[0] * c + m[2] * dd, m[1] * c + m[3] * dd, m[0] * dx + m[2] * dy + m[4], m[1] * dx + m[3] * dy + m[5]];
            self.collect(gi, sub, depth + 1, out);
            if fl & 0x20 == 0 {
                return Some(());
            }
        }
    }
}

pub fn flatten(c: &Contour, steps: u32) -> Vec<[f32; 2]> {
    let n = c.len();
    if n < 2 {
        return Vec::new();
    }
    let first = c.iter().position(|p| p.2);
    let (sx, sy, rot) = match first {
        Some(i) => (c[i].0, c[i].1, i),
        None => ((c[0].0 + c[1].0) * 0.5, (c[0].1 + c[1].1) * 0.5, 1),
    };
    let pts: Vec<(f32, f32, bool)> = (0..n).map(|k| c[(rot + k) % n]).collect();
    let mut out = vec![[sx, sy]];
    let (mut cur, mut ctrl): ([f32; 2], Option<[f32; 2]>) = ([sx, sy], None);
    let quad = |out: &mut Vec<[f32; 2]>, a: [f32; 2], q: [f32; 2], b: [f32; 2]| {
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let u = 1.0 - t;
            out.push([u * u * a[0] + 2.0 * u * t * q[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * q[1] + t * t * b[1]]);
        }
    };
    let skip = if first.is_some() { 1 } else { 0 };
    for p in pts.iter().skip(skip).chain(std::iter::once(&(sx, sy, true))) {
        let q = [p.0, p.1];
        match (ctrl, p.2) {
            (None, true) => {
                out.push(q);
                cur = q;
            }
            (None, false) => ctrl = Some(q),
            (Some(k), true) => {
                quad(&mut out, cur, k, q);
                cur = q;
                ctrl = None;
            }
            (Some(k), false) => {
                let mid = [(k[0] + q[0]) * 0.5, (k[1] + q[1]) * 0.5];
                quad(&mut out, cur, k, mid);
                cur = mid;
                ctrl = Some(q);
            }
        }
    }
    out.pop();
    out.dedup();
    out
}
