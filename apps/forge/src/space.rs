use crate::digest::{Hash, Sink};
use crate::solid::{Put, solids};
use crate::stage::Stage;
use crate::touch::{Meet, brush, many as many_of, meet, tol};
use engine_core_mesh::v::*;
use engine_core_trace::bvh::Bvh as Tree;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

pub struct Node {
    pub id: u32,
    pub nth: u32,
    pub span: u32,
    pub put: Put,
    pub name: u32,
    pub root: u32,
}

pub struct World {
    pub key: u128,
    pub ids: Vec<String>,
    pub nodes: Vec<Node>,
    pub names: Vec<String>,
    pub roots: Vec<String>,
    pub lo: V3,
    pub hi: V3,
    pub flush: f32,
    packs: Vec<(u32, u32, u32)>,
    index: HashMap<String, u32>,
    tris: Vec<u32>,
    owner: Vec<OnceLock<Vec<u32>>>,
    pub tree: Tree,
    meets: OnceLock<Vec<(u32, u32, Meet)>>,
}

static LAST: Mutex<Option<(u128, Arc<World>)>> = Mutex::new(None);

pub fn bare(seg: &str) -> &str {
    seg.split_once('#').map_or(seg, |x| x.0)
}

pub fn root(name: &str) -> &str {
    name.split_once('.').map_or(name, |x| x.0)
}

pub struct Ties<'a> {
    links: std::collections::HashSet<(&'a str, &'a str)>,
    own: HashMap<&'a str, Vec<&'a str>>,
}

pub fn heads(name: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(name), |n| n.rsplit_once('.').map(|x| x.0))
}

impl<'a> Ties<'a> {
    pub fn new(st: &'a Stage) -> Ties<'a> {
        let mut own: HashMap<&str, Vec<&str>> = HashMap::new();
        for (k, v) in &st.names {
            own.entry(k.split('|').next().unwrap_or(k)).or_default().push(v);
        }
        Ties { links: st.links.iter().flat_map(|(a, b)| [(a.as_str(), b.as_str()), (b.as_str(), a.as_str())]).collect(), own }
    }

    pub fn tied(&self, a: &str, b: &str) -> bool {
        !self.links.is_empty() && heads(a).any(|x| heads(b).any(|y| self.links.contains(&(x, y))))
    }

    pub fn objs(&self, a: &str, b: &str) -> bool {
        let of = |x| self.own.get(x).map_or(&[][..], |l| l.as_slice());
        of(a).iter().any(|x| of(b).iter().any(|y| self.tied(x, y)))
    }
}

fn mark(st: &Stage) -> u128 {
    let mut h = Hash::default();
    for id in st.objs.keys() {
        h.text(id);
        let d = st.objs.digest_of(id).unwrap_or(0);
        (0..4).for_each(|i| h.word((d >> (i * 32)) as u32));
        for (n, e) in st.spans.get(id).into_iter().flatten() {
            h.text(n);
            h.word(*e);
        }
    }
    for (k, v) in &st.names {
        h.text(k);
        h.text(v);
    }
    h.end()
}

impl World {
    pub fn of(st: &Stage) -> Arc<World> {
        let key = mark(st);
        if let Ok(l) = LAST.lock()
            && let Some((k, w)) = l.as_ref()
            && *k == key
        {
            return w.clone();
        }
        let w = Arc::new(World { key, ..World::build(st) });
        if let Ok(mut l) = LAST.lock() {
            *l = Some((key, w.clone()));
        }
        w
    }

    fn build(st: &Stage) -> World {
        let ids: Vec<String> = st.objs.keys().filter(|id| !id.starts_with('~')).cloned().collect();
        let none = Vec::new();
        let objs: Vec<_> = ids.iter().map(|i| (&st.objs[i], st.spans.get(i).unwrap_or(&none))).collect();
        crate::voice::lap("space 开始");
        let cuts = crate::par::rows(ids.len() as u32, &|i| solids(&objs[i as usize].0.mesh, objs[i as usize].1));
        let mut names: Vec<String> = Vec::new();
        let mut known: HashMap<String, u32> = HashMap::new();
        let mut take = |n: String| *known.entry(n).or_insert_with_key(|n| { names.push(n.clone()); names.len() as u32 - 1 });
        let (mut plan, mut packs) = (Vec::new(), Vec::new());
        for (i, id) in ids.iter().enumerate() {
            let (o, spans) = objs[i];
            let places = o.places();
            packs.push((plan.len() as u32, cuts[i].iter().map(|s| s.len() as u32).sum(), places.len() as u32));
            for (nth, x) in places.iter().enumerate() {
                for (k, l) in cuts[i].iter().enumerate() {
                    let part = spans.get(k).filter(|_| cuts[i].len() == spans.len()).map_or("", |s| s.0.as_str());
                    let turn = spans[..k.min(spans.len())].iter().filter(|s| s.0 == part).count();
                    let name = st.names.get(&format!("{id}|{part}|{turn}#{nth}")).or_else(|| st.names.get(&format!("{id}|{part}|0#{nth}"))).cloned().unwrap_or_else(|| {
                        let tail = part.split_once('.').map_or(String::new(), |x| format!(".{}", x.1));
                        if places.len() > 1 { format!("{id}#{}{tail}", nth + 1) } else { format!("{id}{tail}") }
                    });
                    let name = take(name);
                    l.iter().for_each(|s| plan.push((i as u32, nth as u32, k as u32, s, *x, name)));
                }
            }
        }
        crate::voice::lap("space 拆块");
        let puts = crate::par::rows(plan.len() as u32, &|i| Put::new(plan[i as usize].3, plan[i as usize].4));
        crate::voice::lap("space 摆放");
        let mut roots: Vec<String> = Vec::new();
        let mut seen: HashMap<&str, u32> = HashMap::new();
        let nodes: Vec<Node> = plan.iter().zip(puts).map(|((id, nth, span, _, _, name), put)| {
            let r = root(&names[*name as usize]);
            let root = *seen.entry(r).or_insert_with(|| { roots.push(r.to_string()); roots.len() as u32 - 1 });
            Node { id: *id, nth: *nth, span: *span, put, name: *name, root }
        }).collect();
        crate::voice::lap("space 起名");
        let (lo, hi) = nodes.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), n| (vmin(a, n.put.lo), vmax(b, n.put.hi)));
        let tree = Tree::build(&nodes.iter().map(|n| (n.put.lo, n.put.hi)).collect::<Vec<_>>());
        let index = ids.iter().enumerate().map(|(i, n)| (n.clone(), i as u32)).collect();
        let (tris, owner) = (objs.iter().map(|o| o.0.mesh.nt() as u32).collect(), ids.iter().map(|_| OnceLock::new()).collect());
        World { key: 0, ids, nodes, names, roots, lo, hi, flush: (dist(lo, hi) * 1e-5).clamp(1e-4, 2e-3), packs, index, tris, owner, tree, meets: OnceLock::new() }
    }

    pub fn hit(&self, sc: &crate::scene::RScene, tri: u32) -> Option<u32> {
        let o = sc.obj_at(tri) as usize;
        let id = if sc.names.len() == self.ids.len() { o } else { *self.index.get(&sc.names[o])? as usize };
        let (nth, local) = match sc.bvh.find(tri) {
            Some((i, k)) => (sc.bvh.list[i].nth - 1, k),
            None => { let d = tri - sc.spans[o].0; (d / self.tris[id].max(1), d % self.tris[id].max(1)) }
        };
        let (from, step, many) = self.packs[id];
        let own = self.owner[id].get_or_init(|| {
            let mut l = vec![u32::MAX; self.tris[id] as usize];
            (0..step).for_each(|k| self.nodes[(from + k) as usize].put.s.from.iter().for_each(|t| l[*t as usize] = k));
            l
        });
        let k = *own.get(local as usize)?;
        (k != u32::MAX && nth < many).then(|| from + nth * step + k)
    }

    pub fn cast(&self, o: V3, d: V3, tmin: f32, tmax: f32, mut take: impl FnMut(u32) -> bool) -> Option<(f32, u32)> {
        let mut best = None;
        self.tree.walk_from(o, engine_core_trace::bvh::recip(d), tmin, tmax, |i, far| {
            if !take(i) {
                return None;
            }
            let h = self.nodes[i as usize].put.hit(o, d, tmin, far)?;
            best = Some((h.0, i));
            Some(h.0)
        });
        best
    }

    pub fn name(&self, i: usize) -> &str {
        &self.names[self.nodes[i].name as usize]
    }

    pub fn near(&self, lo: V3, hi: V3, mut f: impl FnMut(u32)) {
        if self.tree.items.is_empty() {
            return;
        }
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop() {
            let n = &self.tree.nodes[i as usize];
            if (0..3).any(|k| n.lo[k] > hi[k] || n.hi[k] < lo[k]) {
                continue;
            }
            if n.n == 0 {
                stack.extend([n.a, n.a + 1]);
                continue;
            }
            for k in n.a..n.a + n.n {
                let j = self.tree.items[k as usize];
                let p = &self.nodes[j as usize].put;
                if (0..3).all(|k| p.lo[k] <= hi[k] && p.hi[k] >= lo[k]) {
                    f(j);
                }
            }
        }
    }

    pub fn meets(&self) -> &[(u32, u32, Meet)] {
        self.meets.get_or_init(|| {
            let e = 0.004;
            let found = crate::par::rows(self.nodes.len() as u32, &|i| {
                let (n, mut l) = (&self.nodes[i as usize], Vec::new());
                self.near(sub(n.put.lo, [e; 3]), add(n.put.hi, [e; 3]), |j| {
                    let o = &self.nodes[j as usize];
                    if j > i && (o.id != n.id || o.nth != n.nth || n.nth == 0) && !n.put.apart(&o.put, tol(&n.put, &o.put)) {
                        l.push(j);
                    }
                });
                l.sort();
                l
            });
            crate::voice::lap("space 找对");
            let pairs: Vec<(u32, u32)> = found.into_iter().enumerate().flat_map(|(i, l)| l.into_iter().map(move |j| (i as u32, j))).collect();
            let mut whole = vec![([f32::MAX; 3], [f32::MIN; 3]); self.roots.len()];
            self.nodes.iter().for_each(|n| { let b = &mut whole[n.root as usize]; *b = (vmin(b.0, n.put.lo), vmax(b.1, n.put.hi)) });
            let mut many = vec![0usize; self.roots.len()];
            self.nodes.iter().for_each(|n| many[n.root as usize] += 1);
            let lot = if pairs.len() > 200_000 { 64 } else { 1 };
            let speck = |n: &Node| many[n.root as usize] > 600 && self.packs[n.id as usize].2 >= 8 && n.put.size() < dist(whole[n.root as usize].0, whole[n.root as usize].1) * 0.05;
            let got = crate::par::rows(pairs.len().div_ceil(lot) as u32, &|c| pairs[c as usize * lot..(c as usize * lot + lot).min(pairs.len())].iter().filter_map(|(i, j)| {
                let (a, b) = (&self.nodes[*i as usize], &self.nodes[*j as usize]);
                if a.root == b.root && (speck(a) || speck(b)) { Some(Meet { at: mul(add(a.put.mid(), b.put.mid()), 0.5), thick: f32::INFINITY, ..Default::default() }) } else if speck(a) && speck(b) { brush(&a.put, &b.put) } else if pairs.len() > 200_000 { many_of(&a.put, &b.put, self.flush) } else { meet(&a.put, &b.put, self.flush) }.map(|m| (*i, *j, m))
            }).collect::<Vec<_>>());
            crate::voice::lap(&format!("space {} 对", pairs.len()));
            let mut out: Vec<(u32, u32, Meet)> = Vec::with_capacity(got.len());
            for (i, j, m) in got.into_iter().flatten() {
                let n = &self.nodes[i as usize];
                if self.nodes[j as usize].id == n.id && self.nodes[j as usize].nth == n.nth {
                    let (_, step, many) = self.packs[n.id as usize];
                    let back = n.put.x.inverse();
                    for t in 1..many {
                        let (p, q) = (i + t * step, j + t * step);
                        if let Some(back) = &back {
                            out.push((p, q, m.moved(&self.nodes[p as usize].put.x.mul(*back))));
                        }
                    }
                }
                out.push((i, j, m));
            }
            out
        })
    }

    pub fn find(&self, q: &str) -> Vec<u32> {
        let want: Vec<&str> = q.split('.').map(str::trim).collect();
        let fits = |seg: &str, w: &str| if w.contains('#') { seg == w } else { bare(seg) == w };
        let (mut top, mut deep) = (vec![false; self.names.len()], vec![false; self.names.len()]);
        for (k, n) in self.names.iter().enumerate() {
            let have: Vec<&str> = n.split('.').collect();
            for s in 0..(have.len() + 1).saturating_sub(want.len()) {
                if have[s..].iter().zip(&want).all(|(a, b)| fits(a, b)) {
                    if s == 0 { top[k] = true } else { deep[k] = true }
                    break;
                }
            }
        }
        let use_ = if top.contains(&true) { top } else { deep };
        (0..self.nodes.len() as u32).filter(|i| use_[self.nodes[*i as usize].name as usize]).collect()
    }

    pub fn like(&self, q: &str) -> Vec<String> {
        let q = bare(q.rsplit('.').next().unwrap_or(q));
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for n in &self.names {
            n.split('.').for_each(|s| *count.entry(bare(s).to_string()).or_default() += 1);
        }
        let score = |s: &str| s.chars().filter(|c| q.contains(*c)).count() * 100 / s.chars().count().max(1);
        let mut l: Vec<(usize, usize, String)> = count.into_iter().map(|(s, n)| (score(&s), n, s)).collect();
        l.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        l.into_iter().take(12).map(|x| x.2).collect()
    }

    pub fn sum(&self, l: &[u32]) -> String {
        let mut have: Vec<u32> = l.iter().map(|i| self.nodes[*i as usize].name).collect();
        have.sort();
        have.dedup();
        let Some(first) = have.first().map(|n| self.names[*n as usize].as_str()) else { return String::new() };
        let mut cut = first.len();
        loop {
            let head = &first[..cut];
            let under = |n: &str| n.strip_prefix(head).is_some_and(|r| r.is_empty() || r.starts_with('.'));
            if have.iter().all(|n| under(&self.names[*n as usize])) {
                return if have.len() > 1 && self.names.iter().filter(|n| under(n)).count() > have.len() { format!("{head} ({} parts)", have.len()) } else { head.to_string() };
            }
            match head.rfind('.') {
                Some(k) => cut = k,
                None => break,
            }
        }
        let show: Vec<&str> = have.iter().take(3).map(|n| self.names[*n as usize].as_str()).collect();
        if have.len() > 3 { format!("{} and {} more", show.join(", "), have.len() - show.len()) } else { show.join(", ") }
    }
}
