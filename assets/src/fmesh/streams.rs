use super::Bad;
use super::block::{Blocks, pack};
use super::frame::{Frame, Section};
use super::packed::{Chunk, PARTS, Packed, RAW, offsets, sizes};

type Tag = &'static [u8; 4];

const FIXED: [Tag; 6] = [b"SRCE", b"TEXS", b"MATS", b"SCEN", b"MESH", b"INDX"];
const LANES: [Tag; 6] = [b"PLAC", b"REST", b"LOOK", b"UVHI", b"UVLO", b"UV2S"];

pub fn known() -> Vec<(Tag, u16)> {
    FIXED.iter().chain(&LANES).map(|t| (*t, 1)).collect()
}

fn total(c: &Chunk) -> usize {
    c.levels.last().map_or(0, |l| (l.first + l.count) as usize)
}

pub fn write(meshes: &[Packed], list: &mut Vec<Section>) {
    for (k, tag) in LANES.iter().enumerate() {
        let mut raw = Vec::new();
        for (m, c) in meshes.iter().flat_map(|m| m.chunks.iter().map(move |c| (m, c))) {
            let at = offsets(c.kind, c.n, m.own_uv2);
            raw.extend_from_slice(&c.vertex[at[k]..at[k + 1]]);
        }
        if !raw.is_empty() {
            list.push(pack(tag, PARTS[k], &raw));
        }
    }
    let index: Vec<u8> = meshes.iter().flat_map(|m| &m.chunks).flat_map(|c| c.index[..total(c) * 2].iter().copied()).collect();
    list.push(pack(b"INDX", 2, &index));
}

pub fn read(f: &Frame, meshes: &mut [Packed]) -> Result<(), Bad> {
    for (k, tag) in LANES.iter().enumerate() {
        let want: usize = meshes.iter().flat_map(|m| m.chunks.iter().filter(|c| sizes(c.kind, m.own_uv2)[k] > 0)).map(|c| c.n).sum();
        if want == 0 {
            continue;
        }
        let b = Blocks::read(f.need(tag)?, PARTS[k])?;
        if b.count != want {
            return Err(Bad::broken(format!("section {} has the wrong count", String::from_utf8_lossy(*tag))));
        }
        b.fill(meshes.iter_mut().flat_map(|m| {
            let own = m.own_uv2;
            m.chunks.iter_mut().map(move |c| {
                let at = offsets(c.kind, c.n, own);
                &mut c.vertex[at[k]..at[k + 1]]
            })
        }))?;
    }
    if meshes.iter().flat_map(|m| &m.chunks).filter(|c| c.kind == RAW).any(|c| (0..c.n).any(|i| c.position(i).iter().any(|x| !x.is_finite()))) {
        return Err(Bad::broken("a vertex holds a number that is not finite"));
    }
    corners(f, meshes)
}

fn corners(f: &Frame, meshes: &mut [Packed]) -> Result<(), Bad> {
    let b = Blocks::read(f.need(b"INDX")?, 2)?;
    if b.count != meshes.iter().flat_map(|m| &m.chunks).map(total).sum::<usize>() {
        return Err(Bad::broken("wrong number of indices"));
    }
    b.fill(meshes.iter_mut().flat_map(|m| m.chunks.iter_mut()).map(|c| {
        let n = total(c) * 2;
        c.index = vec![0; n.next_multiple_of(4)];
        &mut c.index[..n]
    }))?;
    for c in meshes.iter().flat_map(|m| &m.chunks) {
        for l in &c.levels {
            let s = &c.index[l.first as usize * 2..(l.first + l.count) as usize * 2];
            if s.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32).max().is_some_and(|m| m >= l.verts) {
                return Err(Bad::broken("index out of range"));
            }
        }
    }
    Ok(())
}
