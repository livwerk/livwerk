use engine_core_mesh::v::V3;

fn half(x: f32) -> u16 {
    let b = x.clamp(-65504.0, 65504.0).to_bits();
    let (s, e, m) = ((b >> 16 & 0x8000) as u16, (b >> 23 & 255) as i32 - 112, b & 0x7f_ffff);
    if e <= 0 {
        if e < -10 { return s }
        let m = m | 0x80_0000;
        return s | (m >> (14 - e)) as u16;
    }
    s | ((e as u32) << 10 | m >> 13).min(0x7bff) as u16
}

pub fn bytes(px: &[V3], w: u32, h: u32) -> Vec<u8> {
    let mut o: Vec<u8> = vec![0x76, 0x2f, 0x31, 0x01, 2, 0, 0, 0];
    let mut attr = |name: &str, ty: &str, v: &[u8]| {
        o.extend(name.as_bytes());
        o.push(0);
        o.extend(ty.as_bytes());
        o.push(0);
        o.extend((v.len() as u32).to_le_bytes());
        o.extend(v);
    };
    let mut ch = Vec::new();
    for c in [b'B', b'G', b'R'] {
        ch.extend([c, 0]);
        ch.extend(1u32.to_le_bytes());
        ch.extend([0; 4]);
        ch.extend(1u32.to_le_bytes());
        ch.extend(1u32.to_le_bytes());
    }
    ch.push(0);
    let window: Vec<u8> = [0, 0, w - 1, h - 1].iter().flat_map(|x: &u32| x.to_le_bytes()).collect();
    attr("channels", "chlist", &ch);
    attr("compression", "compression", &[0]);
    attr("dataWindow", "box2i", &window);
    attr("displayWindow", "box2i", &window);
    attr("lineOrder", "lineOrder", &[0]);
    attr("pixelAspectRatio", "float", &1f32.to_le_bytes());
    attr("screenWindowCenter", "v2f", &[0; 8]);
    attr("screenWindowWidth", "float", &1f32.to_le_bytes());
    o.push(0);
    let row = w as usize * 6;
    let start = o.len() + h as usize * 8;
    (0..h as usize).for_each(|y| o.extend(((start + y * (row + 8)) as u64).to_le_bytes()));
    for y in 0..h {
        o.extend(y.to_le_bytes());
        o.extend((row as u32).to_le_bytes());
        for c in [2, 1, 0] {
            for x in 0..w {
                o.extend(half(px[(y * w + x) as usize][c]).to_le_bytes());
            }
        }
    }
    o
}
