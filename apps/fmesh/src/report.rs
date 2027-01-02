use crate::bake::Line;
use engine_assets::fmesh::doc::{Doc, Manifest, source};
use engine_assets::fmesh::frame::Frame;
use engine_assets::fmesh::packed::sizes;

pub fn lines(l: &[Line]) {
    for x in l {
        println!("  {:<28} V {:>7} T {:>7} 块 {:>2} 原样/20字节/24字节 {}/{}/{} 格距 {} 误差 {:.2} mm 贴图 {:.3} 像素 法线 {:.4} 度", x.name, x.verts, x.tris, x.chunks, x.kinds[0], x.kinds[1], x.kinds[2], x.step.map_or("-".into(), |s| format!("{:.3} mm", s * 1e3)), x.off.pos * 1e3, x.off.texel, x.off.angle);
    }
}

pub fn total(name: &str, doc: &Doc, l: &[Line], file: usize, glb: usize) {
    let sum = |f: &dyn Fn(&Line) -> usize| l.iter().map(f).sum::<usize>();
    let top = |f: &dyn Fn(&Line) -> f32| l.iter().map(f).fold(0.0, f32::max);
    let old: usize = sum(&|x| x.verts * 32);
    let kinds: [usize; 3] = [0, 1, 2].map(|k| sum(&|x| x.kinds[k]));
    let new: usize = doc.meshes.iter().map(|m| m.chunks.iter().map(|c| c.vertex.len()).sum::<usize>()).sum();
    let index: usize = doc.meshes.iter().map(|m| m.chunks.iter().map(|c| c.index.len()).sum::<usize>()).sum();
    let own: u64 = doc.texs.iter().filter(|t| t.mix.is_none() && t.file.is_empty()).map(|t| t.len).sum();
    println!("BAKE {name} 顶点 {} → {} 三角 {} 网格 {} 块 {} 原样/20/24 {}/{}/{} 顶点字节 {old} → {new} 索引 {index} 最大误差 {:.2} mm {:.3} 像素 {:.4} 度 文件 {file} 内嵌图另存 {own} GLB {glb}", sum(&|x| x.verts), kinds.iter().sum::<usize>(), sum(&|x| x.tris), l.len(), sum(&|x| x.chunks), kinds[0], kinds[1], kinds[2], top(&|x| x.off.pos) * 1e3, top(&|x| x.off.texel), top(&|x| x.off.angle));
}

pub fn same(a: &[u8], b: &[u8]) -> Result<(), String> {
    let bare = |b: &[u8]| -> Result<(u32, Vec<u8>), String> {
        let major = Frame::open(b).map_err(|e| e.to_string())?.major;
        let mut d = Doc::read(b).map_err(|e| e.to_string())?;
        (d.source, d.more) = (Vec::new(), Vec::new());
        Ok((major, d.bytes()))
    };
    let ((va, a), (vb, b)) = (bare(a)?, bare(b)?);
    println!("SAME 主版本 {va} 和 {vb}:解开后的顶点、索引、材质、贴图表、摆放{}", if a == b { "逐字节一样" } else { "不一样" });
    if a == b { Ok(()) } else { Err("The contents differ".into()) }
}

pub fn fresh(b: &[u8], glb: &std::path::Path) -> Result<(), String> {
    let f = Frame::open(b).map_err(|e| e.to_string())?;
    let told = source(&f).map_err(|e| e.to_string())?.into_iter().find(|x| x.0 == "hash").map(|x| x.1);
    let now = engine_assets::fmesh::wire::hex(engine_assets::fmesh::wire::digest(&std::fs::read(glb).map_err(|e| e.to_string())?));
    if told.as_deref() == Some(&now) { println!("FRESH 和 GLB 对得上"); Ok(()) } else { Err("GLB 改过,该重烘".into()) }
}

fn read_manifest(path: &std::path::Path) -> Result<Manifest, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    Manifest::read_seek(&mut file).map_err(|e| e.to_string())
}

pub fn brief(path: &std::path::Path) -> Result<(), String> {
    let d = read_manifest(path)?;
    let per_proto: Vec<u64> = d.protos.iter().map(|(_, parts)| {
        parts.iter().map(|[mesh, _]| d.meshes[*mesh as usize].levels[0].triangles as u64).sum()
    }).collect();
    let placed = d.placed.iter().try_fold(0u64, |sum, p| sum.checked_add(per_proto[p.proto as usize]))
        .ok_or_else(|| "Total of placed triangles overflows".to_string())?;
    let out = serde_json::json!({
        "path": path.to_string_lossy(), "major": d.major, "minor": d.minor, "bytes": d.bytes,
        "materials": d.mats.len(), "textures": d.texs.len(), "protos": d.protos.len(),
        "placed": d.placed.len(), "lights": d.lights.len(), "meshes": d.meshes.len(),
        "lod0_triangles_protos": per_proto.iter().sum::<u64>(), "lod0_triangles_placed": placed,
        "max_lod_levels": d.meshes.iter().map(|m| m.levels.len()).max().unwrap_or(0)
    });
    println!("{out}");
    Ok(())
}

pub fn manifest(path: &std::path::Path) -> Result<(), String> {
    print_manifest(path, None)
}

pub fn page(path: &std::path::Path, only: &str, offset: usize, limit: usize) -> Result<(), String> {
    print_manifest(path, Some((only, offset, limit)))
}

fn print_manifest(path: &std::path::Path, page: Option<(&str, usize, usize)>) -> Result<(), String> {
    use engine_assets::extras::LightKind;
    use engine_assets::fmesh::{tex, wire};
    use serde_json::{Value, json};
    fn section<T>(out: &mut Value, page: Option<(&str, usize, usize)>, name: &str, rows: &[T],
                  render: impl Fn(&T) -> Value) -> Result<(), String> {
        let rows = if let Some((only, offset, limit)) = page {
            if only != name { return Ok(()); }
            let total = rows.len();
            let tail = rows.get(offset..).ok_or_else(|| format!("--offset {offset} is beyond {name}, which has {total}"))?;
            out["offset"] = json!(offset);
            out["total"] = json!(total);
            &tail[..limit.min(tail.len())]
        } else {
            rows
        };
        out[name] = Value::Array(rows.iter().map(render).collect());
        Ok(())
    }

    let d = read_manifest(path)?;
    let mut out = json!({
        "path": path.to_string_lossy(), "major": d.major, "minor": d.minor, "bytes": d.bytes,
        "metadata_only": true
    });
    if page.is_none() {
        out["source"] = json!(d.source);
        out["notes"] = json!(d.notes);
    }
    section(&mut out, page, "textures", &d.texs, |t| {
        let mix = t.mix.as_ref().map(|m| {
            let from = m.from.map(|s| s.map(|s| json!({"texture": s.tex, "same": s.same, "warp": s.warp})));
            json!({"nums": m.nums, "from": from})
        });
        let local = t.mix.is_none().then(|| tex::stored(std::path::Path::new(""), t));
        json!({
            "name": t.name, "id": wire::hex(t.id), "bytes": t.len, "size": t.size, "ext": t.ext,
            "file": t.file, "local_candidate": local, "mix": mix
        })
    })?;
    section(&mut out, page, "materials", &d.mats, |row| {
        let m = &row.material;
        json!({
            "name": m.name, "base_color": m.base_color, "base_image": usize::try_from(m.base_image).ok(),
            "double_sided": m.double_sided, "alpha_mode": m.alpha_mode, "maps": row.maps, "params": row.params
        })
    })?;
    section(&mut out, page, "meshes", &d.meshes, |m| {
        let levels: Vec<_> = m.levels.iter().map(|l| json!({"vertices": l.vertices, "triangles": l.triangles, "error": l.error})).collect();
        json!({"bounds": m.bounds, "own_uv2": m.own_uv2, "made": m.made, "chunks": m.chunks, "levels": levels})
    })?;
    section(&mut out, page, "protos", &d.protos, |(name, parts)| {
        let pieces: Vec<_> = parts.iter().map(|[mesh, material]| json!({"mesh": mesh, "material": material})).collect();
        json!({"name": name, "pieces": pieces})
    })?;
    section(&mut out, page, "placed", &d.placed, |p| json!({"proto": p.proto, "xf": p.xf, "color": p.color}))?;
    section(&mut out, page, "lights", &d.lights, |l| json!({
        "name": l.name, "kind": match l.kind { LightKind::Sun => "sun", LightKind::Point => "point", LightKind::Spot => "spot" }, "local_cols": l.local.to_cols_array(),
        "color": l.color, "intensity": l.intensity, "range": l.range, "cone": l.cone
    }))?;
    println!("{out}");
    Ok(())
}

pub fn info(b: &[u8]) -> Result<(), String> {
    let f = Frame::open(b).map_err(|e| e.to_string())?;
    println!("FMESH 主版本 {} 次版本 {} 共 {} 字节", f.major, f.minor, f.whole.len());
    for (k, v) in source(&f).map_err(|e| e.to_string())? {
        println!("  {k} = {v}");
    }
    for e in &f.list {
        println!("  段 {} 第 {} 版 {} 位置 {} 长 {}", e.name(), e.version, if e.must { "必须认识" } else { "可以跳过" }, e.at, e.len);
    }
    let doc = Doc::read(b).map_err(|e| e.to_string())?;
    let chunks: Vec<_> = doc.meshes.iter().flat_map(|m| &m.chunks).collect();
    println!("  网格 {} 块 {} 顶点 {} 每顶点 {:?} 贴图 {} 材质 {} 摆放 {}", doc.meshes.len(), chunks.len(), chunks.iter().map(|c| c.n).sum::<usize>(), [0u8, 1, 2].map(|k| (sizes(k, false).iter().sum::<usize>(), chunks.iter().filter(|c| c.kind == k).map(|c| c.n).sum::<usize>())), doc.texs.len(), doc.mats.len(), doc.placed.len());
    Ok(())
}
