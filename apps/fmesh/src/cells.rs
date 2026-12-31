use engine_assets::Model;
use engine_assets::model::MeshPart;
use glam::Vec3;
use std::collections::{BTreeMap, HashMap};

const WIDE: f32 = 4.0;
const CELL: f32 = 5.0;
const LEAST: usize = 2500;

fn root(up: &mut [u32], mut i: u32) -> u32 {
    while up[i as usize] != i {
        up[i as usize] = up[up[i as usize] as usize];
        i = up[i as usize];
    }
    i
}

fn groups(p: &MeshPart, at: &[Vec3]) -> Vec<Vec<u32>> {
    let mut spots: HashMap<[u32; 3], u32> = HashMap::new();
    let same: Vec<u32> = p.positions.iter().enumerate().map(|(i, v)| *spots.entry(v.map(|x| (x + 0.0).to_bits())).or_insert(i as u32)).collect();
    let mut up: Vec<u32> = (0..p.positions.len() as u32).collect();
    for t in p.indices.chunks_exact(3) {
        let a = root(&mut up, same[t[0] as usize]);
        for v in &t[1..] {
            let b = root(&mut up, same[*v as usize]);
            up[b as usize] = a;
        }
    }
    let mut pieces: HashMap<u32, (Vec3, Vec3, Vec<u32>)> = HashMap::new();
    for (k, t) in p.indices.chunks_exact(3).enumerate() {
        let e = pieces.entry(root(&mut up, same[t[0] as usize])).or_insert((Vec3::MAX, Vec3::MIN, Vec::new()));
        t.iter().for_each(|v| (e.0, e.1) = (e.0.min(at[*v as usize]), e.1.max(at[*v as usize])));
        e.2.push(k as u32);
    }
    let mut cells: BTreeMap<[i32; 4], Vec<u32>> = BTreeMap::new();
    for (lo, hi, l) in pieces.into_values() {
        let big = (hi - lo).max_element() > CELL * 1.5;
        let c = ((lo + hi) * 0.5 / CELL).floor();
        cells.entry(if big { [i32::MAX; 4] } else { [0, c.y as i32, c.x as i32, c.z as i32] }).or_default().extend(l);
    }
    let mut list: Vec<([i32; 4], Vec<u32>)> = cells.into_iter().collect();
    while list.len() > 1 {
        let Some(k) = (0..list.len()).filter(|k| list[*k].1.len() < LEAST).min_by_key(|k| list[*k].1.len()) else { break };
        let (key, l) = list.remove(k);
        let far = |o: &[i32; 4]| (0..4).map(|i| (o[i] as i64 - key[i] as i64).abs().min(1 << 20)).map(|d| d * d).sum::<i64>();
        let Some(to) = list.iter_mut().min_by_key(|o| far(&o.0)) else { break };
        to.1.extend(l);
    }
    list.into_iter().map(|mut x| { x.1.sort_unstable(); x.1 }).collect()
}

fn some<T: Copy>(all: &[T], ids: &[u32]) -> Vec<T> {
    if all.is_empty() { Vec::new() } else { ids.iter().map(|i| all[*i as usize]).collect() }
}

pub fn cut(m: &mut Model) -> (usize, usize) {
    let world = engine_assets::Pose::rest(m).world;
    let (mut wide, mut made) = (0, 0);
    for i in 0..m.parts.len() {
        let p = &m.parts[i];
        let busy = m.lods.get(i).is_some_and(|l| !l.is_empty()) || m.extras.inst.get(i).is_some_and(|l| !l.is_empty());
        if busy || p.skin >= 0 || !p.morphs.is_empty() || p.indices.len() / 3 < LEAST * 2 {
            continue;
        }
        let xf = world.get(p.node).copied().unwrap_or_default();
        let at: Vec<Vec3> = p.positions.iter().map(|v| xf.transform_point3(Vec3::from(*v))).collect();
        let (lo, hi) = at.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        if (hi - lo).length() * 0.5 < WIDE {
            continue;
        }
        let list = groups(p, &at);
        if list.len() < 2 {
            continue;
        }
        (wide, made) = (wide + 1, made + list.len());
        let old = m.parts[i].clone();
        let uv2 = m.uv2.get(i).cloned().unwrap_or_default();
        for (k, tris) in list.into_iter().enumerate() {
            let mut to = vec![u32::MAX; old.positions.len()];
            let mut ids: Vec<u32> = Vec::new();
            let indices = tris.iter().flat_map(|t| old.indices[*t as usize * 3..*t as usize * 3 + 3].iter()).map(|v| {
                if to[*v as usize] == u32::MAX {
                    to[*v as usize] = ids.len() as u32;
                    ids.push(*v);
                }
                to[*v as usize]
            }).collect();
            let new = MeshPart { positions: some(&old.positions, &ids), normals: some(&old.normals, &ids), uvs: some(&old.uvs, &ids), joints: some(&old.joints, &ids), weights: some(&old.weights, &ids), dirs: some(&old.dirs, &ids), colors: some(&old.colors, &ids), indices, name: old.name.clone(), morphs: Vec::new(), morph_default: Vec::new(), ..old };
            let two = some(&uv2, &ids);
            if k == 0 {
                m.parts[i] = new;
                if let Some(u) = m.uv2.get_mut(i) {
                    *u = two;
                }
            } else {
                m.parts.push(new);
                let n = m.parts.len();
                if !m.lods.is_empty() { m.lods.resize(n, Vec::new()) }
                if !m.extras.inst.is_empty() { m.extras.inst.resize(n, Vec::new()) }
                if !m.uv2.is_empty() {
                    m.uv2.resize(n, Vec::new());
                    m.uv2[n - 1] = two;
                }
            }
        }
    }
    (wide, made)
}
