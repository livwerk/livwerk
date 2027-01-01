use super::{face, flagged, flipped, sample_ray};
use crate::cam;
use crate::digest::{Hash, In, Out, Sink};
use crate::keep::Keep;
use crate::rays::Rows;
use crate::scene::RScene;
use crate::stage::Stage;
use engine_api::ApiError;
use engine_core_mesh::v::*;
use engine_core_trace::bvh::{Bvh, Node, recip};
use engine_core_trace::scene::{xf_dir, xf_point};

const CELL: u32 = 256;
const VIEWS: [&str; 5] = ["iso", "iso2", "front", "right", "top"];
const PIXELS: usize = CELL as usize * CELL as usize * VIEWS.len();

#[derive(Clone, Copy)]
struct Part {
    key: u128,
    world: (V3, V3),
    local: Node,
    inv: Rows,
}

fn parts(sc: &RScene, ids: &[String], st: &Stage) -> Option<Vec<Part>> {
    if ids.len() > 32767 || sc.bvh.end != 0 || sc.bvh.list.len() > 65536 || sc.sc.mats.iter().any(|m| matches!(m.alpha, engine_core_trace::Alpha::Mask(_))) {
        return None;
    }
    let mut keys = vec![None; sc.bvh.protos.len()];
    sc.bvh.list.iter().map(|x| {
        let p = &sc.bvh.protos[x.proto as usize];
        let slot = &mut keys[x.proto as usize];
        let key = if let Some(k) = *slot {
            k
        } else {
            let mut h = Hash::default();
            h.word(x.obj);
            h.bytes(&st.objs.digest_of(&ids[x.obj as usize])?.to_le_bytes());
            for (k, name) in st.objs.peek(&ids[x.obj as usize])?.mesh.mats.iter().enumerate() {
                h.text(name);
                h.word(sc.sc.mats.get(x.mat as usize + k)?.two_sided as u32);
            }
            let k = h.end();
            *slot = Some(k);
            k
        };
        let local = *p.bvh.bvh.nodes.first()?;
        let (lo, hi) = p.bvh.bounds();
        let mut world = ([f32::MAX; 3], [f32::MIN; 3]);
        for k in 0..8 {
            let q = x.xf.point([0, 1, 2].map(|c| if k >> c & 1 == 0 { lo[c] } else { hi[c] }));
            if !q.into_iter().all(f32::is_finite) {
                return None;
            }
            world = (vmin(world.0, q), vmax(world.1, q));
        }
        if !x.inv.iter().flatten().all(|v| v.is_finite()) {
            return None;
        }
        Some(Part { key, world, local, inv: x.inv })
    }).collect()
}

impl Part {
    fn save(&self, out: &mut Out) {
        out.bytes(&self.key.to_le_bytes());
        for v in [self.world.0, self.world.1, self.local.lo, self.local.hi].into_iter().flatten().chain(self.inv.into_iter().flatten()) {
            out.word(v.to_bits());
        }
    }

    fn load(r: &mut In<'_>) -> Option<Self> {
        let key = u128::from_le_bytes(r.take(16)?.try_into().ok()?);
        let mut next = || r.word().map(f32::from_bits);
        let mut point = || Some([next()?, next()?, next()?]);
        let world = (point()?, point()?);
        let local = Node { lo: point()?, hi: point()?, a: 0, n: 0 };
        let mut inv = [[0.0; 4]; 3];
        for v in inv.iter_mut().flatten() {
            *v = next()?;
        }
        Some(Self { key, world, local, inv })
    }

    fn touched(&self, o: V3, d: V3, far: f32) -> bool {
        Bvh::slab(&self.local, xf_point(&self.inv, o), recip(xf_dir(&self.inv, d)), 1e-4, far).is_some()
    }
}

#[derive(Default)]
struct Changes {
    parts: Vec<(Part, Part)>,
    bounds: Vec<(Node, Node)>,
    reordered: Vec<Node>,
}

impl Changes {
    fn between(old: &[Part], new: &[Part]) -> Option<Self> {
        let mut change = Self::default();
        let mut rebuild = false;
        for (&a, &b) in old.iter().zip(new) {
            let moved = a.world != b.world;
            rebuild |= moved;
            if moved || a.key != b.key || a.inv != b.inv || a.local.lo != b.local.lo || a.local.hi != b.local.hi {
                change.parts.push((a, b));
                if change.parts.len() > 8 {
                    return None;
                }
            }
        }
        if rebuild {
            let tree = |parts: &[Part]| Bvh::build(&parts.iter().map(|p| p.world).collect::<Vec<_>>());
            let (a, b) = (tree(old), tree(new));
            change.compare((&a, 0), (&b, 0));
        }
        (change.bounds.len() + change.reordered.len() <= 16).then_some(change)
    }

    fn compare(&mut self, (a, i): (&Bvh, usize), (b, j): (&Bvh, usize)) {
        let (x, y) = (a.nodes[i], b.nodes[j]);
        if x.lo != y.lo || x.hi != y.hi {
            self.bounds.push((x, y));
        }
        if x.n == 0 && y.n == 0 {
            for k in 0..2 {
                self.compare((a, x.a as usize + k), (b, y.a as usize + k));
            }
        } else if x.n != y.n || a.items[x.a as usize..(x.a + x.n) as usize] != b.items[y.a as usize..(y.a + y.n) as usize] {
            self.reordered.push(x);
            self.reordered.push(y);
        }
    }

    fn dirty(&self, o: V3, d: V3, far: f32) -> bool {
        let inv = recip(d);
        let entry = |n: &Node| Bvh::slab(n, o, inv, 1e-4, far);
        self.reordered.iter().any(|n| entry(n).is_some())
            || self.bounds.iter().any(|(a, b)| entry(a) != entry(b))
            || self.parts.iter().any(|(a, b)| a.touched(o, d, far) || b.touched(o, d, far))
    }
}

fn previous<'a>(bytes: &'a [u8], now: &[Part], count: usize) -> Option<(Changes, &'a [u8])> {
    let mut r = In(bytes);
    let old = (0..now.len()).map(|_| Part::load(&mut r)).collect::<Option<Vec<_>>>()?;
    if r.0.len() != PIXELS * 2 || r.0.chunks_exact(2).any(|b| u16::from_le_bytes([b[0], b[1]]) as usize > count * 2) {
        return None;
    }
    Some((Changes::between(&old, now)?, r.0))
}

pub(crate) fn check(sc: &RScene, ids: &[String], st: &Stage, keep: Option<&Keep>) -> Result<Vec<(String, f32)>, ApiError> {
    let Some(keep) = keep else { return flipped(sc, ids, CELL) };
    let Some(now) = parts(sc, ids, st) else { return flipped(sc, ids, CELL) };
    let far = len(sub(sc.hi, sc.lo)) * 20.0 + 1000.0;
    let mut key = Hash::default();
    keep.stamp(&mut key);
    key.text("backs-v1");
    key.word(CELL);
    key.word(now.len() as u32);
    key.word(ids.len() as u32);
    for id in ids {
        key.text(id);
    }
    let mut cams = Vec::new();
    for name in VIEWS {
        let c = cam::named(name, sc.lo, sc.hi, 1.0)?;
        key.text(name);
        key.word(c.ortho.is_some() as u32);
        for v in [sc.lo, sc.hi, c.pos, c.fwd, c.right, c.up, [far, c.tan_half, c.ortho.unwrap_or_default()]].into_iter().flatten() {
            if !v.is_finite() {
                return flipped(sc, ids, CELL);
            }
            key.word(v.to_bits());
        }
        cams.push(c);
    }
    let key = key.end();
    let data = keep.load(key, "backs");
    let prev = data.as_deref().and_then(|bytes| previous(bytes, &now, ids.len()));
    let rows = crate::par::rows(CELL * cams.len() as u32, &|row| {
        let c = &cams[(row / CELL) as usize];
        core::array::from_fn::<u16, { CELL as usize }, _>(|x| {
            let (o, d) = sample_ray(c, x as u32, row % CELL, CELL);
            if let Some((change, pixels)) = &prev {
                if !change.dirty(o, d, far) {
                    let i = (row as usize * CELL as usize + x) * 2;
                    return u16::from_le_bytes([pixels[i], pixels[i + 1]]);
                }
            }
            face(sc, o, d, far).map_or(0, |(obj, back)| 1 + 2 * obj as u16 + back as u16)
        })
    });
    let mut sum = vec![(0u32, 0u32); ids.len()];
    let mut out = Out(Vec::with_capacity(112 * now.len() + PIXELS * 2));
    for p in now {
        p.save(&mut out);
    }
    for code in rows.into_iter().flatten() {
        out.bytes(&code.to_le_bytes());
        if code != 0 {
            let n = &mut sum[(code as usize - 1) / 2];
            n.0 += 1;
            n.1 += ((code - 1) & 1) as u32;
        }
    }
    if data.as_deref() != Some(out.0.as_slice()) {
        keep.save(key, "backs", &out.0);
    }
    Ok(flagged(ids, sum))
}
