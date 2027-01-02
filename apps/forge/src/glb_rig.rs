use crate::glb_in::{bad, flip, local};
use crate::q;
use crate::rig::{Bone, Rig};
use engine_api::{ApiError, Value};
use engine_assets::glb::Glb;
use engine_core_mesh::v::*;

fn extra_nodes(joints: &[usize], parent: &[usize]) -> Vec<usize> {
    let chain = |mut n: usize| {
        let mut v = vec![n];
        while parent[n] != usize::MAX && v.len() < 1000 {
            n = parent[n];
            v.push(n);
        }
        v
    };
    let Some(&j0) = joints.first() else { return Vec::new() };
    let mut count = std::collections::BTreeMap::new();
    for j in joints {
        for a in chain(*j) {
            *count.entry(a).or_insert(0usize) += 1;
        }
    }
    let Some(lca) = chain(j0).into_iter().find(|a| count[a] == joints.len()) else { return Vec::new() };
    let mut extra = Vec::new();
    for j in joints.iter().filter(|j| **j != lca) {
        for a in chain(*j).into_iter().skip(1) {
            if !joints.contains(&a) && !extra.contains(&a) {
                extra.push(a);
            }
            if a == lca {
                break;
            }
        }
    }
    extra
}

pub(crate) fn read_rig(g: &Glb, skin: &Value, world: &dyn Fn(usize) -> Xf, parent: &[usize], notes: &mut Vec<String>) -> Result<(Rig, Vec<u16>, Vec<Xf>, Vec<usize>), ApiError> {
    let nodes = g.arr("nodes");
    let joints: Vec<usize> = skin["joints"].as_array().into_iter().flatten().filter_map(|j| j.as_u64().map(|j| j as usize)).filter(|j| *j < nodes.len()).collect();
    let extra = extra_nodes(&joints, parent);
    let members: Vec<usize> = joints.iter().chain(&extra).copied().collect();
    let ibm: Vec<f32> = match skin["inverseBindMatrices"].as_u64() {
        Some(i) => g.floats(i as usize).map_err(bad)?.1,
        None => Vec::new(),
    };
    let depth = |mut n: usize| {
        let mut d = 0;
        while parent[n] != usize::MAX && d < 1000 {
            n = parent[n];
            d += 1;
        }
        d
    };
    let mut order: Vec<usize> = (0..members.len()).collect();
    order.sort_by_key(|k| (depth(members[*k]), *k));
    let mut map = vec![0u16; members.len()];
    let mut rig = Rig::default();
    let mut fix = vec![Xf::ID; joints.len()];
    let mut nodes_of = Vec::with_capacity(members.len());
    for (bi, &k) in order.iter().enumerate() {
        map[k] = bi as u16;
        let node = members[k];
        nodes_of.push(node);
        let (mut up, mut local) = (parent[node], local(&nodes[node]));
        while up != usize::MAX && !members.contains(&up) {
            local = self::local(&nodes[up]).mul(local);
            up = parent[up];
        }
        let pb = if up == usize::MAX { -1 } else { map[members.iter().position(|j| *j == up).unwrap_or(0)] as i32 };
        let (t, r, s) = q::decompose(flip(local)).unwrap_or_else(|| {
            notes.push(format!("Bone {} is sheared or mirrored at rest. Only its translation was used", nodes[node]["name"].as_str().unwrap_or("?")));
            (flip(local).t, q::QID, [1.0; 3])
        });
        let name = nodes[node]["name"].as_str().map(str::to_string).unwrap_or_else(|| if k < joints.len() { format!("joint{k}") } else { format!("node{node}") });
        rig.bones.push(Bone { name, parent: pb, t, r, s, tail: [f32::NAN; 3] });
        if k >= joints.len() {
            continue;
        }
        let m = if ibm.len() >= (k + 1) * 16 {
            let c = &ibm[k * 16..k * 16 + 16];
            Xf { x: [c[0], c[1], c[2]], y: [c[4], c[5], c[6]], z: [c[8], c[9], c[10]], t: [c[12], c[13], c[14]] }
        } else {
            world(node).inverse().unwrap_or(Xf::ID)
        };
        fix[k] = world(node).mul(m);
    }
    let heads: Vec<V3> = rig.rest_world().iter().map(|w| w.t).collect();
    for i in 0..rig.bones.len() {
        let child = rig.bones.iter().position(|b| b.parent == i as i32);
        rig.bones[i].tail = match (child, rig.bones[i].parent) {
            (Some(c), _) => heads[c],
            (None, p) if p >= 0 => madd(heads[i], sub(heads[i], heads[p as usize]), 0.5),
            _ => add(heads[i], [0.0, 0.05, 0.0]),
        };
    }
    map.truncate(joints.len());
    Ok((rig, map, fix, nodes_of))
}
