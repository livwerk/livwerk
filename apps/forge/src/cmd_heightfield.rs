use crate::{args, cmd_io::io_err, cmd_mesh};
use engine_api::{ApiError, Registry, Value};
use engine_core_mesh::{
    Mesh,
    v::{Y, norm_or},
};
use std::io::{Read, Seek, SeekFrom};

pub fn register(reg: &mut Registry) {
    cmd_mesh::placed(reg.command("mesh.heightfield", "小端 float32 高度图转地形。每行沿 +X、下一行沿 +Z,值是 Y(米)。原图左上样本在 x=z=0。可按行列号分块或抽稀,相邻块共边用相同的采样号,法线取原图邻点,UV 按本块实际距离展开", |ctx, a| {
        let path = args::path(a, "path")?;
        let mut file = std::fs::File::open(&path).map_err(|e| io_err("read height map", &path, e))?;
        cmd_mesh::add(ctx, a, read_tile(a, &mut file)?)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .arg("path", "string", "高度图文件")
    .arg("width", "number", "原图每行样本数,行数从文件长度推算")
    .opt("skip", "number", "0", "略过文件头多少字节")
    .opt("step", "number", "1", "原图相邻采样点的距离(米)")
    .opt("cols", "number[]", "所有列", "保留的列号,从 0 起,严格递增")
    .opt("rows", "number[]", "所有行", "保留的行号,从 0 起,严格递增")
    .opt("inset", "number", "0", "UV 四边各缩进多少(贴图边长 N、首末样本在像素中心时给 0.5/N)"))
    .example(r#"{"id":"hill","path":"hill.f32","width":513,"step":2,"at":[-512,0,-512]}"#);
}

fn axis(a: &Value, key: &str, n: usize) -> Result<Vec<usize>, ApiError> {
    let Some(v) = a.get(key) else {
        if n > MAX_POINTS / 2 {
            return Err(ApiError::bad_args("Terrain too large. Split it with cols / rows"));
        }
        return Ok((0..n).collect());
    };
    let indices = v.as_array().and_then(|l| l.iter().map(|x| x.as_u64().and_then(|i| usize::try_from(i).ok())).collect::<Option<Vec<_>>>());
    indices
        .filter(|s| s.len() >= 2 && s[s.len() - 1] < n && s.windows(2).all(|p| p[0] < p[1]))
        .ok_or_else(|| args::bad(key, format!("needs at least two increasing integers in 0 … {}", n - 1), v))
}

const MAX_POINTS: usize = 4_194_304;

fn read_tile(a: &Value, file: &mut (impl Read + Seek)) -> Result<Mesh, ApiError> {
    let io = |e| io_err("read height map", std::path::Path::new(args::s(a, "path", "")), e);
    let len = usize::try_from(file.seek(SeekFrom::End(0)).map_err(io)?).map_err(|_| ApiError::bad_args("Height map file too large"))?;
    let integer = |k: &str| a[k].as_u64().and_then(|i| usize::try_from(i).ok()).ok_or_else(|| args::bad(k, "must be a non-negative integer", &a[k]));
    let skip = if a.get("skip").is_some() { integer("skip")? } else { 0 };
    let len = len.checked_sub(skip).ok_or_else(|| args::bad("skip", "exceeds the file length", &a["skip"]))?;
    let w = integer("width")?;
    if w < 2 || w > len / 8 || len % (4 * w) != 0 {
        return Err(args::bad("width", format!("leaves {} bytes after the header. Complete float32 rows are required, at least 2 × 2", len), &a["width"]));
    }
    let h = len / (4 * w);
    let step = args::pos(a, "step", 1.)?;
    let inset = args::f(a, "inset", 0.);
    if !(0.0..0.5).contains(&inset) {
        return Err(args::bad("inset", "must be in [0, 0.5)", &a["inset"]));
    }
    let xs = axis(a, "cols", w)?;
    let zs = axis(a, "rows", h)?;
    if xs.len().saturating_mul(zs.len()) > MAX_POINTS {
        return Err(ApiError::bad_args("More than 4194304 points in one block. Split or thin it with cols / rows"));
    }
    let x0 = xs[0].saturating_sub(1);
    let x1 = (xs[xs.len() - 1] + 1).min(w - 1);
    let pitch = (x1 - x0 + 1) * 4;
    let mut rows = Vec::new();
    for &z in &zs {
        for r in z.saturating_sub(1)..=(z + 1).min(h - 1) {
            if rows.last().is_none_or(|&last| r > last) {
                rows.push(r);
            }
        }
    }
    let sparse = pitch > xs.len() * 8 * 4;
    let stride_bytes = if sparse { xs.len() * 12 } else { pitch };
    let mut data = vec![0u8; stride_bytes * rows.len()];
    let mut read = |x: usize, z: usize, dst: &mut [u8]| -> Result<(), ApiError> {
        file.seek(SeekFrom::Start((skip + (z * w + x) * 4) as u64)).map_err(io)?;
        file.read_exact(dst).map_err(io)
    };
    for (&z, line) in rows.iter().zip(data.chunks_exact_mut(stride_bytes)) {
        if sparse {
            for (&x, triple) in xs.iter().zip(line.chunks_exact_mut(12)) {
                let start = if x == 0 { 4 } else { 0 };
                let end = if x == w - 1 { 8 } else { 12 };
                read(x.saturating_sub(1), z, &mut triple[start..end])?;
            }
        } else {
            read(x0, z, line)?;
        }
    }
    let height = |x: usize, i: usize, j: usize| -> Result<f32, ApiError> {
        let col = if sparse { i * 3 + 1 + x - xs[i] } else { x - x0 };
        let i = j * stride_bytes + col * 4;
        let z = rows[j];
        let y = f32::from_le_bytes(data[i..i + 4].try_into().unwrap());
        if y.is_finite() { Ok(y) } else { Err(ApiError::bad_args(format!("Height map row {z}, column {x} (from 0) is not a finite number"))) }
    };
    let uv = |k: usize, s: &[usize]| inset + (1. - 2. * inset) * ((k - s[0]) as f32 / (s[s.len() - 1] - s[0]) as f32);
    let mut mesh = Mesh::new();
    let mat = mesh.mat(args::s(a, "mat", "default"));
    let stride = xs.len() as u32;
    for (j, &z) in zs.iter().enumerate() {
        let (t, b) = (z.saturating_sub(1), (z + 1).min(h - 1));
        let line = rows.binary_search(&z).unwrap();
        for (i, &x) in xs.iter().enumerate() {
            let (l, r) = (x.saturating_sub(1), (x + 1).min(w - 1));
            let dx = (height(r, i, line)? - height(l, i, line)?) / (r - l) as f32;
            let dz = (height(x, i, line + (b - z))? - height(x, i, line - (z - t))?) / (b - t) as f32;
            let p = [x as f32 * step, height(x, i, line)?, z as f32 * step];
            let n = norm_or([-dx, step, -dz], Y);
            if !p.iter().chain(&n).all(|v| v.is_finite()) {
                return Err(ApiError::bad_args("Height or spacing too large: terrain vertices overflow"));
            }
            let k = mesh.push(p, n, [uv(x, &xs), uv(z, &zs)], [255; 4]);
            if i > 0 && j > 0 {
                mesh.push_tri(k - stride - 1, k - 1, k - stride, mat);
                mesh.push_tri(k - stride, k - 1, k, mat);
            }
        }
    }
    Ok(mesh)
}
