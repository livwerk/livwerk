use crate::rt_feat::Feat;
use engine_core_mesh::v::*;
use std::fmt::Write as _;

fn perp(d: V3) -> (V3, V3) {
    let a = if d[0].abs() < 0.6 { X } else { Y };
    let u = norm_or(cross(d, a), Z);
    (u, cross(d, u))
}

fn tube(out: &mut String, nv: &mut usize, a: V3, b: V3, r: f32) {
    let (u, v) = perp(norm_or(sub(b, a), X));
    let ring = |c: V3| (0..3).map(|k| {
        let t = k as f32 * 2.0944;
        madd(madd(c, u, r * t.cos()), v, r * t.sin())
    }).collect::<Vec<_>>();
    for p in ring(a).into_iter().chain(ring(b)) {
        let _ = writeln!(out, "v {} {} {}", p[0], p[1], p[2]);
    }
    let o = *nv + 1;
    for k in 0..3 {
        let (i, j) = (k, (k + 1) % 3);
        let _ = writeln!(out, "f {} {} {}\nf {} {} {}", o + i, o + j, o + 3 + j, o + i, o + 3 + j, o + 3 + i);
    }
    *nv += 6;
}

fn octa(out: &mut String, nv: &mut usize, c: V3, r: f32) {
    for d in [X, mul(X, -1.0), Y, mul(Y, -1.0), Z, mul(Z, -1.0)] {
        let p = madd(c, d, r);
        let _ = writeln!(out, "v {} {} {}", p[0], p[1], p[2]);
    }
    let o = *nv + 1;
    for (a, b) in [(0, 2), (2, 1), (1, 3), (3, 0)] {
        let _ = writeln!(out, "f {} {} {}\nf {} {} {}", o + a, o + b, o + 4, o + b, o + a, o + 5);
    }
    *nv += 6;
}

pub fn feat(prefix: &str, pos: &[V3], f: &Feat, r: f32) -> Result<(), String> {
    crate::fence::write(std::path::Path::new(prefix)).map_err(|e| e.msg)?;
    if let Some(dir) = std::path::Path::new(prefix).parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("dump:建不了目录 {}:{e}", dir.display()))?;
    }
    let save = |name: &str, s: String| std::fs::write(format!("{prefix}_{name}.obj"), s).map_err(|e| format!("dump:存不了 {prefix}_{name}.obj:{e}"));
    let flip = |p: V3| [-p[0], p[1], p[2]];
    let (mut s, mut nv) = (String::new(), 0usize);
    for seg in &f.segs {
        tube(&mut s, &mut nv, flip(seg[0]), flip(seg[1]), r);
    }
    save("crease", s)?;
    let (mut s, mut nv) = (String::new(), 0usize);
    for seg in &f.raw {
        tube(&mut s, &mut nv, flip(seg[0]), flip(seg[1]), r);
    }
    save("raw", s)?;
    for (k, name) in [(1u8, "end"), (2, "junction"), (3, "turn")] {
        let (mut s, mut nv) = (String::new(), 0usize);
        for (v, t) in f.ctype.iter().enumerate() {
            if *t == k {
                octa(&mut s, &mut nv, flip(pos[v]), r * 3.0);
            }
        }
        save(name, s)?;
    }
    Ok(())
}
