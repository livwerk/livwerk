use engine_assets::gltf_splat::Cloud;
use engine_core_base::fm;

pub fn read(b: &[u8]) -> Result<Cloud, String> {
    const END: &[u8] = b"end_header\n";
    let at = b.windows(END.len()).take(65536).position(|w| w == END).ok_or("Not a PLY file (no end_header)")?;
    let head = std::str::from_utf8(&b[..at]).map_err(|_| "The PLY header is not text")?;
    if !head.starts_with("ply") || !head.contains("format binary_little_endian") {
        return Err("Only little-endian binary PLY is supported".into());
    }
    let (mut n, mut stride, mut props) = (0usize, 0usize, Vec::<(&str, usize, bool)>::new());
    let mut mine = false;
    for l in head.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.as_slice() {
            ["element", "vertex", c] => (n, mine) = (c.parse().map_err(|_| "Invalid vertex count in the PLY")?, true),
            ["element", ..] if n == 0 => return Err("The first PLY element must be vertex".into()),
            ["element", ..] => mine = false,
            ["property", ty, name] if mine => {
                let size = match *ty { "float" | "float32" | "int" | "uint" | "int32" | "uint32" => 4, "double" | "float64" => 8, "short" | "ushort" | "int16" | "uint16" => 2, _ => 1 };
                props.push((name, stride, matches!(*ty, "float" | "float32")));
                stride += size;
            }
            _ => {}
        }
    }
    let data = &b[at + END.len()..];
    if n == 0 || stride == 0 || data.len() / stride < n {
        return Err("Too little PLY data".into());
    }
    let col = |name: &str| props.iter().find(|p| p.0 == name && p.2).map(|p| p.1);
    let must = |name: &str| col(name).ok_or_else(|| format!("The PLY has no {name}: it does not come from 3DGS training"));
    let get = |i: usize, o: usize| { let k = i * stride + o; f32::from_le_bytes([data[k], data[k + 1], data[k + 2], data[k + 3]]) };
    let three = |k: [&str; 3]| -> Result<[usize; 3], String> { Ok([must(k[0])?, must(k[1])?, must(k[2])?]) };
    let (p, dc, s, op) = (three(["x", "y", "z"])?, three(["f_dc_0", "f_dc_1", "f_dc_2"])?, three(["scale_0", "scale_1", "scale_2"])?, must("opacity")?);
    let r = [must("rot_1")?, must("rot_2")?, must("rot_3")?, must("rot_0")?];
    let rest: Vec<usize> = (0..45).map_while(|k| col(&format!("f_rest_{k}"))).collect();
    let per = match rest.len() { 45.. => 15, 24.. => 8, 9.. => 3, _ => 0 };
    let mut sh = vec![(0..n).map(|i| dc.map(|o| get(i, o))).collect::<Vec<[f32; 3]>>()];
    sh.extend((0..per).map(|k| (0..n).map(|i| [0, 1, 2].map(|c| get(i, rest[c * per + k]))).collect()));
    Ok(Cloud {
        pos: (0..n).map(|i| p.map(|o| get(i, o))).collect(),
        rot: (0..n).map(|i| crate::q::normalize(r.map(|o| get(i, o)))).collect(),
        scale: (0..n).map(|i| s.map(|o| fm::powf(std::f32::consts::E, get(i, o)))).collect(),
        opacity: (0..n).map(|i| 1.0 / (1.0 + fm::powf(std::f32::consts::E, -get(i, op)))).collect(),
        sh,
        linear: false,
    })
}
