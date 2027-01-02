use engine_assets::fmesh::doc::Doc;
use engine_assets::{crew, load_glb, scenery_from};
use std::collections::HashMap;
use std::path::Path;

type P = [f32; 3];

fn at(xf: &[[f32; 4]; 3], p: P) -> P {
    std::array::from_fn(|r| xf[r][0] * p[0] + xf[r][1] * p[1] + xf[r][2] * p[2] + xf[r][3])
}

fn cell(p: P, size: f32) -> [i64; 3] {
    p.map(|x| (x as f64 / size as f64).round() as i64)
}

fn raw(glb: &Path) -> Result<Vec<P>, String> {
    let m = load_glb(&std::fs::read(glb).map_err(|e| e.to_string())?)?.spread(false);
    let (base, _) = crew::solo(|| scenery_from::base_leveled(&m, false, true, None, scenery_from::CAP_ERR, None, || 0.0))?;
    let s = base.scenery.as_ref().ok_or("No scene")?;
    Ok(s.placed.iter().flat_map(|q| s.protos[q.proto as usize].pieces.iter().flat_map(move |x| (0..x.mesh.vertex_count()).map(move |i| at(&q.xf, x.mesh.position(i).to_array())))).collect())
}

fn pressed(f: &Path) -> Result<Vec<P>, String> {
    let d = Doc::read(&std::fs::read(f).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(d.placed.iter().flat_map(|q| d.protos[q.proto as usize].1.iter().flat_map(|x| d.meshes[x[0] as usize].chunks.iter()).flat_map(move |c| (0..c.n).map(move |i| at(&q.xf, c.position(i))))).collect())
}

fn grid(v: &[P], size: f32) -> HashMap<[i64; 3], Vec<P>> {
    let mut out: HashMap<[i64; 3], Vec<P>> = HashMap::new();
    v.iter().for_each(|p| out.entry(cell(*p, size)).or_default().push(*p));
    out
}

fn near(g: &HashMap<[i64; 3], Vec<P>>, p: P, size: f32) -> Option<P> {
    let c = cell(p, size);
    let gap = |q: &P| (0..3).map(|k| (q[k] - p[k]) as f64).map(|d| d * d).sum::<f64>();
    (0..27).filter_map(|k| g.get(&[c[0] + k % 3 - 1, c[1] + k / 3 % 3 - 1, c[2] + k / 9 - 1])).flatten().copied().min_by(|a, b| gap(a).total_cmp(&gap(b)))
}

pub fn run(glbs: [&Path; 2], packs: [&Path; 2]) -> Result<(), String> {
    let (a, b) = (raw(glbs[0])?, grid(&raw(glbs[1])?, 0.002));
    let size = 0.05;
    let (pa, pb) = (grid(&pressed(packs[0])?, size), grid(&pressed(packs[1])?, size));
    let far = |x: P, y: P| (0..3).map(|k| (x[k] - y[k]) as f64).map(|d| d * d).sum::<f64>().sqrt();
    let (mut n, mut before, mut after, mut torn, mut one) = (0, 0f64, 0f64, 0, [0.0; 3]);
    let (mut met, mut parted, mut list) = (0, 0f64, Vec::new());
    for p in a {
        let Some(q) = near(&b, p, 0.002).filter(|q| far(p, *q) < 0.001) else { continue };
        let (Some(x), Some(y)) = (near(&pa, p, size), near(&pb, q, size)) else { continue };
        n += 1;
        before = before.max(far(p, q));
        after = after.max(far(x, y));
        torn += (x != y) as usize;
        if far(p, q) < 0.00005 {
            (met, parted) = (met + 1, parted.max(far(x, y)));
        }
        list.push((far(x, y) - far(p, q), far(p, q), far(x, y), p, x, y));
        one = p;
    }
    println!("SEAM 相接的点 {n} 个 原来最大差 {:.3} mm 压后最大差 {:.3} mm 压后对不上的 {torn} 个 例 {one:?}", before * 1e3, after * 1e3);
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("  其中原来就重合的 {met} 个,压后最多分开 {:.3} mm;其余只是挨得近", parted * 1e3);
    for (more, was, now, p, x, y) in list.iter().take(8).filter(|x| x.0 > 1e-6) {
        println!("  差变大 {:.3} mm:{:.3} → {:.3} 点 {p:?} 压后 {x:?} {y:?}", more * 1e3, was * 1e3, now * 1e3);
    }
    Ok(())
}
