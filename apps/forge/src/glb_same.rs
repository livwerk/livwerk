use crate::digest::{Hash, Sink};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

pub fn shape(m: &Mesh) -> String {
    let (lo, hi) = m.bounds();
    let (c, k) = (mul(add(lo, hi), 0.5), 65536.0 / dist(lo, hi).max(1e-9));
    let mut h = Hash::default();
    h.word(m.nv() as u32);
    h.word(m.nt() as u32);
    m.pos.iter().for_each(|p| (0..3).for_each(|i| h.word(((p[i] - c[i]) * k).round() as i32 as u32)));
    m.idx.iter().for_each(|i| h.word(*i));
    m.mats.iter().for_each(|n| h.text(n));
    m.tri_mat.iter().for_each(|x| h.word(*x as u32));
    format!("{:x}", h.end())
}

pub fn whole(m: &Mesh) -> String {
    let mut h = Hash::default();
    h.text(&shape(m));
    m.nrm.iter().for_each(|n| (0..3).for_each(|i| h.word((n[i] * 127.0).round() as i32 as u32)));
    m.uv.iter().for_each(|u| (0..2).for_each(|i| h.word((u[i] * 65536.0).round() as i32 as u32)));
    m.col.iter().for_each(|c| h.word(u32::from_le_bytes(*c)));
    format!("{:x}", h.end())
}
