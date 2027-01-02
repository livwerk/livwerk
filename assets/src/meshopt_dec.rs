type R<T> = Result<T, String>;

const SHORT: &str = "meshopt data is cut off";

struct In<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> R<&'a [u8]> {
        let s = self.at.checked_add(n).and_then(|e| self.b.get(self.at..e)).ok_or(SHORT)?;
        self.at += n;
        Ok(s)
    }

    fn byte(&mut self) -> R<u8> {
        Ok(self.take(1)?[0])
    }

    fn varint(&mut self) -> R<u32> {
        let mut v = 0u32;
        for k in 0..5 {
            let b = self.byte()?;
            v |= ((b & 127) as u32).wrapping_shl(k * 7);
            if b < 128 {
                return Ok(v);
            }
        }
        Err("meshopt: a variable-length integer is too long".into())
    }

    fn done(&self) -> R<()> {
        if self.at == self.b.len() { Ok(()) } else { Err("meshopt: wrong data length".into()) }
    }
}

fn group(s: &mut In, bits: u32, out: &mut [u8]) -> R<()> {
    match bits {
        0 => out.fill(0),
        8 => out.copy_from_slice(s.take(16)?),
        _ => {
            let packed = s.take(2 * bits as usize)?;
            let (per, full) = (8 / bits as usize, (1u8 << bits) - 1);
            for (i, o) in out.iter_mut().enumerate() {
                let k = i % per;
                let shift = if bits == 1 { k as u32 } else { 8 - bits * (k as u32 + 1) };
                let v = packed[i / per] >> shift & full;
                *o = if v == full { s.byte()? } else { v };
            }
        }
    }
    Ok(())
}

fn column(s: &mut In, n: usize, widths: [u32; 4], out: &mut [u8]) -> R<()> {
    let groups = n.div_ceil(16);
    let head = s.take(groups.div_ceil(4))?;
    for g in 0..groups {
        let w = widths[(head[g / 4] >> (g % 4 * 2) & 3) as usize];
        group(s, w, &mut out[g * 16..g * 16 + 16])?;
    }
    Ok(())
}

fn zig8(v: u8) -> u8 {
    (v >> 1) ^ (v & 1).wrapping_neg()
}

fn zig16(v: u16) -> u16 {
    (v >> 1) ^ (v & 1).wrapping_neg()
}

fn zig32(v: u32) -> u32 {
    (v >> 1) ^ (v & 1).wrapping_neg()
}

fn attributes(b: &[u8], count: usize, stride: usize) -> R<Vec<u8>> {
    if stride == 0 || stride > 256 || stride % 4 != 0 {
        return Err(format!("meshopt: byteStride {stride} is invalid"));
    }
    let v1 = match b.first() {
        Some(0xa0) => false,
        Some(0xa1) => true,
        _ => return Err("meshopt: unknown version of vertex data".into()),
    };
    let tail = stride + if v1 { stride / 4 } else { 0 };
    let pad = tail.max(if v1 { 24 } else { 32 });
    let end = b.len().checked_sub(pad).filter(|e| *e >= 1).ok_or(SHORT)?;
    let foot = &b[b.len() - tail..];
    let mut last = foot[..stride].to_vec();
    let modes: Vec<u8> = if v1 { foot[stride..].to_vec() } else { vec![0; stride / 4] };
    if modes.iter().any(|m| m & 15 > 2 || m & 15 < 2 && m >> 4 != 0) {
        return Err("meshopt: unknown channel mode".into());
    }
    let mut s = In { b: &b[..end], at: 1 };
    let most = (8192 / stride & !15).min(256);
    let mut out = vec![0u8; count.checked_mul(stride).ok_or(SHORT)?];
    let mut col = vec![0u8; 256 * 4];
    let mut at = 0;
    while at < count {
        let n = most.min(count - at);
        let ctrl = if v1 { s.take(stride / 4)? } else { &[] };
        for (c, mode) in modes.iter().enumerate() {
            for k in 0..4 {
                let to = &mut col[k * 256..k * 256 + 256];
                match if v1 { ctrl[c] >> (k * 2) & 3 } else { 4 } {
                    0 => column(&mut s, n, [0, 1, 2, 4], to)?,
                    1 => column(&mut s, n, [1, 2, 4, 8], to)?,
                    2 => to.fill(0),
                    3 => to[..n].copy_from_slice(s.take(n)?),
                    _ => column(&mut s, n, [0, 2, 4, 8], to)?,
                }
            }
            let mut p: [u8; 4] = std::array::from_fn(|k| last[c * 4 + k]);
            for i in 0..n {
                let d: [u8; 4] = std::array::from_fn(|k| col[k * 256 + i]);
                p = match mode & 15 {
                    0 => std::array::from_fn(|k| p[k].wrapping_add(zig8(d[k]))),
                    1 => {
                        let one = |k: usize| u16::from_le_bytes([p[k], p[k + 1]]).wrapping_add(zig16(u16::from_le_bytes([d[k], d[k + 1]]))).to_le_bytes();
                        let (x, y) = (one(0), one(2));
                        [x[0], x[1], y[0], y[1]]
                    }
                    _ => (u32::from_le_bytes(p) ^ u32::from_le_bytes(d).rotate_right((mode >> 4) as u32)).to_le_bytes(),
                };
                let o = (at + i) * stride + c * 4;
                out[o..o + 4].copy_from_slice(&p);
            }
            last[c * 4..c * 4 + 4].copy_from_slice(&p);
        }
        at += n;
    }
    s.done()?;
    Ok(out)
}

struct Fifo {
    edge: [(u32, u32); 16],
    vert: [u32; 16],
    e: usize,
    v: usize,
}

impl Fifo {
    fn edge(&mut self, a: u32, b: u32) {
        self.edge[self.e & 15] = (a, b);
        self.e += 1;
    }
    fn vert(&mut self, a: u32) {
        self.vert[self.v & 15] = a;
        self.v += 1;
    }
    fn edge_at(&self, k: usize) -> (u32, u32) {
        self.edge[self.e.wrapping_sub(1 + k) & 15]
    }
    fn vert_at(&self, k: usize) -> u32 {
        self.vert[self.v.wrapping_sub(1 + k) & 15]
    }
}

fn triangles(b: &[u8], count: usize) -> R<Vec<u32>> {
    if count % 3 != 0 {
        return Err("meshopt: the number of triangle indices is not a multiple of 3".into());
    }
    let version = match b.first() {
        Some(0xe0) => 0,
        Some(0xe1) => 1,
        _ => return Err("meshopt: unknown version of triangle data".into()),
    };
    let tris = count / 3;
    if b.len() < 1 + tris + 16 {
        return Err(SHORT.into());
    }
    let (codes, aux) = (&b[1..1 + tris], &b[b.len() - 16..]);
    let mut s = In { b: &b[..b.len() - 16], at: 1 + tris };
    let mut f = Fifo { edge: [(0, 0); 16], vert: [0; 16], e: 0, v: 0 };
    let (mut next, mut last) = (0u32, 0u32);
    let mut out = Vec::with_capacity(count);
    let cached = if version >= 1 { 13 } else { 15 };
    let step = |s: &mut In, last: &mut u32| -> R<u32> {
        *last = last.wrapping_add(zig32(s.varint()?));
        Ok(*last)
    };
    for &code in codes {
        let (x, y) = ((code >> 4) as usize, (code & 15) as usize);
        if x < 15 {
            let (a, c) = f.edge_at(x);
            let (z, push) = if y == 0 {
                next = next.wrapping_add(1);
                (next.wrapping_sub(1), true)
            } else if y < cached {
                (f.vert_at(y), false)
            } else if y < 15 {
                last = if y == 13 { last.wrapping_sub(1) } else { last.wrapping_add(1) };
                (last, true)
            } else {
                (step(&mut s, &mut last)?, true)
            };
            out.extend([a, c, z]);
            f.edge(z, c);
            f.edge(a, z);
            if push {
                f.vert(z);
            }
            continue;
        }
        let pair = if y < 14 { aux[y] } else { s.byte()? };
        if y >= 14 && pair == 0 {
            next = 0;
        }
        let (z, w) = ((pair >> 4) as usize, (pair & 15) as usize);
        let far = y >= 14;
        let mut fresh = || {
            next = next.wrapping_add(1);
            next.wrapping_sub(1)
        };
        let mut a = if y == 15 { 0 } else { fresh() };
        let mut p = if z == 0 { fresh() } else { f.vert_at(z - 1) };
        let mut q = if w == 0 { fresh() } else { f.vert_at(w - 1) };
        if y == 15 {
            a = step(&mut s, &mut last)?;
        }
        if far && z == 15 {
            p = step(&mut s, &mut last)?;
        }
        if far && w == 15 {
            q = step(&mut s, &mut last)?;
        }
        out.extend([a, p, q]);
        f.vert(a);
        if z == 0 || far && z == 15 {
            f.vert(p);
        }
        if w == 0 || far && w == 15 {
            f.vert(q);
        }
        f.edge(p, a);
        f.edge(q, p);
        f.edge(a, q);
    }
    s.done()?;
    Ok(out)
}

fn sequence(b: &[u8], count: usize) -> R<Vec<u32>> {
    if !matches!(b.first(), Some(0xd0 | 0xd1)) {
        return Err("meshopt: unknown version of index data".into());
    }
    let end = b.len().checked_sub(4).filter(|e| *e >= 1).ok_or(SHORT)?;
    let mut s = In { b: &b[..end], at: 1 };
    let mut last = [0u32; 2];
    let mut out = Vec::with_capacity(count.min(b.len()));
    for _ in 0..count {
        let v = s.varint()?;
        let k = (v & 1) as usize;
        last[k] = last[k].wrapping_add(zig32(v >> 1));
        out.push(last[k]);
    }
    s.done()?;
    Ok(out)
}

fn round(x: f32) -> i32 {
    (x + if x >= 0.0 { 0.5 } else { -0.5 }) as i32
}

fn octahedral(v: [i32; 4], top: f32) -> [i32; 4] {
    let one = v[2] as f32;
    let (mut x, mut y) = (v[0] as f32 / one, v[1] as f32 / one);
    let z = 1.0 - x.abs() - y.abs();
    let t = z.min(0.0);
    (x, y) = (x + if x >= 0.0 { t } else { -t }, y + if y >= 0.0 { t } else { -t });
    let k = top / (x * x + y * y + z * z).sqrt().max(1e-12);
    [round(x * k), round(y * k), round(z * k), v[3]]
}

fn quaternion(v: [i32; 4]) -> [i32; 4] {
    let k = std::f32::consts::FRAC_1_SQRT_2 / (v[3] | 3) as f32;
    let (x, y, z) = (v[0] as f32 * k, v[1] as f32 * k, v[2] as f32 * k);
    let w = (1.0 - x * x - y * y - z * z).max(0.0).sqrt();
    let m = (v[3] & 3) as usize;
    let mut out = [0; 4];
    for (i, c) in [w, x, y, z].into_iter().enumerate() {
        out[(m + i) % 4] = round(c * 32767.0);
    }
    out
}

fn color(v: [i32; 4], bits: u32) -> [i32; 4] {
    let mask = (1i32 << bits) - 1;
    let (y, a) = (v[0] & mask, v[3] & mask);
    let full = ((1i64 << (32 - (a as u32).leading_zeros())) - 1).max(1) as i32;
    let a = a & (full >> 1);
    let k = mask as f32 / full as f32;
    [y + v[1] - v[2], y + v[2], y - v[1] - v[2], a << 1 | a & 1].map(|c| round(c as f32 * k).clamp(0, mask))
}

fn filter(b: &mut [u8], stride: usize, name: &str) -> R<()> {
    let bad = || format!("meshopt: filter {name} does not fit byteStride {stride}");
    let small = stride == 4;
    match name {
        "" | "NONE" => {}
        "EXPONENTIAL" => {
            for c in b.chunks_exact_mut(4) {
                let v = i32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                let (e, m) = (v >> 24, v << 8 >> 8);
                let x = if (-100..=100).contains(&e) { f32::from_bits(((e + 127) as u32) << 23) * m as f32 } else { 0.0 };
                c.copy_from_slice(&x.to_le_bytes());
            }
        }
        "OCTAHEDRAL" | "COLOR" if small => {
            for c in b.chunks_exact_mut(4) {
                let v = [0, 1, 2, 3].map(|k| c[k] as i8 as i32);
                let o = if name == "COLOR" { color(v, 8) } else { octahedral(v, 127.0) };
                (0..4).for_each(|k| c[k] = o[k] as u8);
            }
        }
        "OCTAHEDRAL" | "COLOR" | "QUATERNION" if stride == 8 => {
            for c in b.chunks_exact_mut(8) {
                let v = [0, 1, 2, 3].map(|k| i16::from_le_bytes([c[k * 2], c[k * 2 + 1]]) as i32);
                let o = match name {
                    "COLOR" => color(v, 16),
                    "QUATERNION" => quaternion(v),
                    _ => octahedral(v, 32767.0),
                };
                (0..4).for_each(|k| c[k * 2..k * 2 + 2].copy_from_slice(&(o[k] as u16).to_le_bytes()));
            }
        }
        _ => return Err(bad()),
    }
    Ok(())
}

pub fn decode(b: &[u8], count: usize, stride: usize, mode: &str, how: &str) -> R<Vec<u8>> {
    let pack = |v: Vec<u32>| match stride {
        2 => Ok(v.into_iter().flat_map(|i| (i as u16).to_le_bytes()).collect()),
        4 => Ok(v.into_iter().flat_map(|i| i.to_le_bytes()).collect()),
        _ => Err(format!("meshopt: index byteStride {stride} is invalid")),
    };
    match mode {
        "ATTRIBUTES" => {
            let mut out = attributes(b, count, stride)?;
            filter(&mut out, stride, how)?;
            Ok(out)
        }
        "TRIANGLES" => pack(triangles(b, count)?),
        "INDICES" => pack(sequence(b, count)?),
        _ => Err(format!("meshopt: unknown mode {mode}")),
    }
}
