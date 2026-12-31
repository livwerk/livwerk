use engine_assets::fmesh::doc::Doc;

pub fn print(b: &[u8]) -> Result<(), String> {
    let doc = Doc::read(b).map_err(|e| e.to_string())?;
    let mut at: Vec<Vec<[f32; 12]>> = vec![Vec::new(); doc.protos.len()];
    doc.placed.iter().for_each(|p| at[p.proto as usize].push(std::array::from_fn(|k| p.xf[k / 4][k % 4])));
    for ((name, parts), at) in doc.protos.iter().zip(&at) {
        for [mesh, mat] in parts {
            let m = &doc.meshes[*mesh as usize];
            let most = m.chunks.iter().map(|c| c.levels.len()).max().unwrap_or(0);
            let tris: Vec<u32> = (0..most).map(|k| m.chunks.iter().map(|c| c.levels.get(k).or(c.levels.last()).map_or(0, |s| s.count / 3)).sum()).collect();
            println!("{}", [format!("{name:?}"), format!("{:?}", doc.mats[*mat as usize].material.name), format!("{tris:?}"), format!("{:?}", m.errors), format!("[{:?},{:?}]", m.bounds.0, m.bounds.1), format!("{at:?}"), m.chunks.len().to_string()].join("\t"));
        }
    }
    Ok(())
}
