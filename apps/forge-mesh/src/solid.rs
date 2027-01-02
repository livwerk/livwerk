use crate::digest::{Hash, Pack, Sink};
use crate::ray::Bvh;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

pub struct Solid {
    pub key: u128,
    pub tris: Vec<[V3; 3]>,
    pub from: Vec<u32>,
    tree: std::sync::OnceLock<Bvh>,
    pub lo: V3,
    pub hi: V3,
    pub closed: bool,
    pub vol: f32,
    pub area: f32,
    pub mid: V3,
}

pub fn span(l: &[[V3; 3]]) -> (V3, V3) {
    l.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)))
}

impl Solid {
    pub fn new(key: u128, tris: Vec<[V3; 3]>, from: Vec<u32>, closed: bool) -> Solid {
        let (lo, hi) = span(&tris);
        let c = mul(add(lo, hi), 0.5);
        let (mut vol, mut area, mut vm, mut am) = (0f64, 0f64, [0f64; 3], [0f64; 3]);
        for t in &tris {
            let q = t.map(|p| sub(p, c));
            let v = dot(q[0], cross(q[1], q[2])) as f64 / 6.0;
            let s = len(cross(sub(q[1], q[0]), sub(q[2], q[0]))) as f64 * 0.5;
            (vol, area) = (vol + v, area + s);
            for k in 0..3 {
                let m = (q[0][k] + q[1][k] + q[2][k]) as f64;
                (vm[k], am[k]) = (vm[k] + v * m / 4.0, am[k] + s * m / 3.0);
            }
        }
        let solid = closed && vol.abs() > 1e-12;
        let mid = [0, 1, 2].map(|k| c[k] + if solid { vm[k] / vol } else { am[k] / area.max(1e-20) } as f32);
        Solid { key, tree: Default::default(), tris, from, lo, hi, closed: solid, vol: vol as f32, area: area as f32, mid }
    }

    pub fn bvh(&self) -> &Bvh {
        self.tree.get_or_init(|| Bvh::build(&self.tris))
    }

    pub fn moved(&self, x: &Xf) -> Solid {
        let mut h = Hash::default();
        (0..4).for_each(|i| h.word((self.key >> (i * 32)) as u32));
        x.put(&mut h);
        let odd = x.det() < 0.0;
        Solid::new(h.end(), self.tris.iter().map(|t| { let [a, b, c] = t.map(|p| x.point(p)); if odd { [a, c, b] } else { [a, b, c] } }).collect(), self.from.clone(), self.closed)
    }

    pub fn within(&self, p: V3) -> bool {
        if !self.closed || (0..3).any(|k| p[k] < self.lo[k] || p[k] > self.hi[k]) {
            return false;
        }
        let odd = |d: V3| {
            let (mut n, mut o) = (0, p);
            for _ in 0..96 {
                let Some(h) = self.bvh().hit(o, d, 1e-6, f32::INFINITY) else { break };
                n += 1;
                o = madd(o, d, h.t + 1e-6);
            }
            n % 2 == 1
        };
        let (a, b) = (odd([0.577_35, 0.577_36, 0.577_34]), odd([-0.267_1, 0.801_9, 0.534_4]));
        if a == b { a } else { odd([0.81, -0.19, -0.555]) }
    }
}

const MANY: usize = 40;

fn split(m: &Mesh, class: &[u32], near: &mut [u32], key: u128, range: std::ops::Range<usize>) -> Vec<Solid> {
    let mut all = 0;
    let idx: Vec<u32> = m.idx[range.start * 3..range.end * 3].iter().map(|v| {
        let c = class[*v as usize] as usize;
        if near[c] == u32::MAX {
            near[c] = all;
            all += 1;
        }
        near[c]
    }).collect();
    m.idx[range.start * 3..range.end * 3].iter().for_each(|v| near[class[*v as usize] as usize] = u32::MAX);
    let same: Vec<u32> = (0..all).collect();
    let (comp, n) = topo::components(&idx, &same, all as usize);
    let mut open = vec![false; n];
    let hs = topo::halves(&idx, &same);
    let mut i = 0;
    while i < hs.len() {
        let mut j = i + 1;
        while j < hs.len() && hs[j].lo == hs[i].lo && hs[j].hi == hs[i].hi {
            j += 1;
        }
        if (j - i) % 2 == 1 {
            open[comp[hs[i].tri as usize] as usize] = true;
        }
        i = j;
    }
    let mut out: Vec<(Vec<[V3; 3]>, Vec<u32>, bool)> = open.iter().map(|o| (Vec::new(), Vec::new(), !o)).collect();
    for (k, c) in comp.iter().enumerate() {
        let o = &mut out[*c as usize];
        o.0.push(m.tri_pos(range.start + k));
        o.1.push((range.start + k) as u32);
    }
    let size = |t: &[[V3; 3]]| { let (l, h) = span(t); dist(l, h) };
    let mut out: Vec<_> = out.into_iter().filter(|x| !x.0.is_empty()).map(|x| (size(&x.0), x)).collect();
    let most = out.iter().map(|x| x.0).fold(0f32, f32::max);
    out.retain(|x| x.0 > most * 0.04);
    if out.len() > MANY {
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        let rest = out.split_off(MANY);
        out.push((0.0, (rest.iter().flat_map(|x| x.1.0.iter().copied()).collect(), rest.into_iter().flat_map(|x| x.1.1).collect(), false)));
    }
    out.into_iter().enumerate().map(|(k, (_, (t, from, closed)))| Solid::new(key ^ (k as u128 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835), t, from, closed)).collect()
}

pub fn outward(m: &mut Mesh) {
    let w = joined(&m.pos);
    let (comp, n) = topo::components(&m.idx, &w.class, w.n);
    let mut open = vec![false; n];
    for g in topo::halves(&m.idx, &w.class).chunk_by(|a, b| a.lo == b.lo && a.hi == b.hi).filter(|g| g.len() % 2 == 1) {
        open[comp[g[0].tri as usize] as usize] = true;
    }
    let mut vol = vec![0f64; n];
    for t in 0..m.nt() {
        let p = m.tri_pos(t).map(|q| sub(q, m.pos[0]));
        vol[comp[t] as usize] += dot(p[0], cross(p[1], p[2])) as f64;
    }
    for t in 0..m.nt() {
        let c = comp[t] as usize;
        if !open[c] && vol[c] < 0.0 {
            m.idx.swap(t * 3 + 1, t * 3 + 2);
        }
    }
}

pub fn joined(pos: &[V3]) -> topo::Weld {
    topo::weld(&pos.iter().map(|p| p.map(|x| x + 4.1e-7)).collect::<Vec<_>>(), 1e-6)
}

pub fn mark(m: &Mesh) -> u128 {
    let mut h = Hash::default();
    m.pos.iter().for_each(|p| p.put(&mut h));
    m.idx.iter().for_each(|i| h.word(*i));
    h.end()
}

pub struct Memo<V> {
    map: LazyLock<Mutex<HashMap<u128, (V, u32)>>>,
}

static TURN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn next_turn() {
    TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

impl<V: Clone + Send> Memo<V> {
    pub const fn new() -> Memo<V> {
        Memo { map: LazyLock::new(Default::default) }
    }
    pub fn get(&self, k: u128) -> Option<V> {
        let now = TURN.load(std::sync::atomic::Ordering::Relaxed);
        self.map.lock().ok()?.get_mut(&k).map(|x| { x.1 = now; x.0.clone() })
    }
    pub fn learn(&self, k: u128, v: V) {
        if let Ok(mut m) = self.map.lock() {
            m.entry(k).or_insert((v, TURN.load(std::sync::atomic::Ordering::Relaxed).wrapping_sub(1)));
        }
    }
    pub fn put(&self, k: u128, v: V) {
        if let Ok(mut m) = self.map.lock() {
            m.insert(k, (v, TURN.load(std::sync::atomic::Ordering::Relaxed)));
        }
    }
    pub fn of(&self, k: u128, make: impl FnOnce() -> V) -> V {
        if let Some(v) = self.get(k) {
            return v;
        }
        let v = make();
        self.put(k, v.clone());
        v
    }
    pub fn trim(&self, keep: u32) {
        let now = TURN.load(std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut m) = self.map.lock() {
            m.retain(|_, x| now.wrapping_sub(x.1) <= keep);
        }
    }
    pub fn now(&self) -> Vec<(u128, V)> {
        let now = TURN.load(std::sync::atomic::Ordering::Relaxed);
        self.map.lock().map(|m| {
            let any = m.values().any(|v| v.1 == now);
            m.iter().filter(|(_, v)| !any || v.1 == now).map(|(k, v)| (*k, v.0.clone())).collect()
        }).unwrap_or_default()
    }
}

pub type Cuts = Arc<Vec<Vec<Arc<Solid>>>>;

static MADE: Memo<Cuts> = Memo::new();

pub fn trim() {
    MADE.trim(2);
}

pub fn solids(m: &Mesh, spans: &[(String, u32)]) -> Cuts {
    let geo = mark(m);
    let mut h = Hash::default();
    spans.iter().for_each(|s| h.word(s.1));
    MADE.of(geo ^ h.end(), || {
        let whole = [(String::new(), m.nt() as u32)];
        let l: &[(String, u32)] = if spans.last().is_some_and(|x| x.1 as usize == m.nt()) { spans } else { &whole };
        let w = joined(&m.pos);
        let mut near = vec![u32::MAX; w.n];
        Arc::new((0..l.len()).map(|i| {
            let from = if i == 0 { 0 } else { l[i - 1].1 as usize };
            split(m, &w.class, &mut near, geo ^ (from as u128 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93_A076_1D64_78BD_642F), from..l[i].1 as usize).into_iter().map(Arc::new).collect()
        }).collect())
    })
}

#[derive(Clone)]
pub struct Put {
    pub s: Arc<Solid>,
    pub x: Xf,
    pub inv: Xf,
    pub k: f32,
    pub lo: V3,
    pub hi: V3,
}

impl Put {
    pub fn new(s: &Arc<Solid>, x: Xf) -> Put {
        let l = [len(x.x), len(x.y), len(x.z)];
        let k = (l[0] + l[1] + l[2]) / 3.0;
        let even = l.iter().all(|q| (q - k).abs() < k * 0.01) && [dot(x.x, x.y), dot(x.y, x.z), dot(x.z, x.x)].iter().all(|q| q.abs() < k * k * 0.01) && x.det() > 0.0;
        let (s, x, k) = if even { (s.clone(), x, k) } else { (Arc::new(s.moved(&x)), Xf::ID, 1.0) };
        let (lo, hi) = if x == Xf::ID { (s.lo, s.hi) } else { s.tris.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| { let q = x.point(*p); (vmin(l, q), vmax(h, q)) }) };
        Put { inv: x.inverse().unwrap_or(Xf::ID), s, x, k: k.max(1e-9), lo, hi }
    }
    pub fn size(&self) -> f32 {
        dist(self.lo, self.hi)
    }
    pub fn mid(&self) -> V3 {
        self.x.point(self.s.mid)
    }
    pub fn within(&self, p: V3) -> bool {
        self.s.within(self.inv.point(p))
    }
    pub fn apart(&self, o: &Put, d: f32) -> bool {
        (0..3).any(|k| self.lo[k] > o.hi[k] + d || o.lo[k] > self.hi[k] + d)
    }
    pub fn far(&self, o: &Put) -> f32 {
        len([0, 1, 2].map(|k| (self.lo[k] - o.hi[k]).max(o.lo[k] - self.hi[k]).max(0.0)))
    }
    pub fn hit(&self, o: V3, d: V3, tmin: f32, tmax: f32) -> Option<(f32, V3)> {
        let h = self.s.bvh().hit(self.inv.point(o), self.inv.dir(d), tmin, tmax)?;
        let [a, b, c] = self.s.tris[h.tri as usize];
        Some((h.t, norm_or(self.x.dir(cross(sub(b, a), sub(c, a))), Y)))
    }
}
