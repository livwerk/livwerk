use crate::bool_tri::reach;

type V = [f64; 2];

#[derive(Clone, Copy)]
struct Node {
    v: u32,
    end: u32,
    p: V,
}

pub struct Rim {
    pub a: u32,
    pub b: u32,
    pub end: u32,
}

pub struct Out {
    pub twin: Vec<u32>,
    pub tris: Vec<([u32; 3], [u32; 3])>,
}

fn cr(o: V, a: V, b: V) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn far(a: V, b: V) -> f64 {
    (a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])
}

impl Out {
    pub fn edge(&mut self) -> [u32; 2] {
        let e = self.twin.len() as u32;
        self.twin.extend([e + 1, e]);
        [e, e + 1]
    }

    fn zip(&mut self, x: u32, y: u32) {
        let (a, b) = (self.twin[x as usize], self.twin[y as usize]);
        if a != y {
            self.twin[a as usize] = b;
            self.twin[b as usize] = a;
        }
    }

    fn clip(&mut self, mut ring: Vec<Node>) {
        let mut score = vec![f64::NAN; ring.len()];
        while ring.len() > 1 {
            let n = ring.len();
            if n == 2 {
                return self.zip(ring[0].end, ring[1].end);
            }
            if let Some(i) = (0..n).find(|i| ring[(i + n - 1) % n].v == ring[(i + 1) % n].v) {
                let j = (i + n - 1) % n;
                self.zip(ring[j].end, ring[i].end);
                for k in [i.max(j), i.min(j)] {
                    ring.remove(k);
                    score.remove(k);
                }
                score.fill(f64::NAN);
                continue;
            }
            for i in 0..n {
                if score[i].is_nan() {
                    score[i] = shape(&ring, i);
                }
            }
            let top = |s: &[f64]| (0..n).max_by(|a, b| s[*a].total_cmp(&s[*b]).then(b.cmp(a))).unwrap_or(0);
            let mut i = top(&score);
            if score[i] <= 0.0 {
                score = (0..n).map(|k| shape(&ring, k)).collect();
                i = top(&score);
                if score[i] <= 0.0 {
                    i = last(&ring);
                }
            }
            let (j, k) = ((i + n - 1) % n, (i + 1) % n);
            if n == 3 {
                self.tris.push(([ring[j].v, ring[i].v, ring[k].v], [ring[j].end, ring[i].end, ring[k].end]));
                return;
            }
            let [back, on] = self.edge();
            self.tris.push(([ring[j].v, ring[i].v, ring[k].v], [ring[j].end, ring[i].end, back]));
            ring[j].end = on;
            (score[j], score[k]) = (f64::NAN, f64::NAN);
            ring.remove(i);
            score.remove(i);
        }
    }

    pub fn fill(&mut self, at: &dyn Fn(u32) -> V, rim: &[Rim]) {
        let mut rings: Vec<(f64, Vec<Node>)> = Vec::new();
        let mut holes: Vec<(f64, Vec<Node>)> = Vec::new();
        for l in loops(at, rim) {
            let n = l.len();
            let (o, mut size, mut round) = (l[0].p, 0.0, 0.0);
            for i in 0..n {
                let (a, b) = (l[i].p, l[(i + 1) % n].p);
                size += cr(o, a, b);
                round += far(a, b).sqrt();
            }
            if n < 3 || size.abs() <= round * round * 1e-13 {
                self.clip(l);
            } else if size > 0.0 {
                rings.push((size, l));
            } else {
                holes.push((l.iter().map(|x| x.p[0]).fold(f64::NEG_INFINITY, f64::max), l));
            }
        }
        rings.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1[0].v.cmp(&b.1[0].v)));
        holes.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1[0].v.cmp(&b.1[0].v)));
        if rings.is_empty() {
            return holes.into_iter().for_each(|h| self.clip(h.1));
        }
        let mut own: Vec<Vec<Vec<Node>>> = vec![Vec::new(); rings.len()];
        for (_, h) in holes {
            let k = rings.iter().position(|r| h.iter().filter(|x| holds(&r.1, x.p)).count() * 2 > h.len()).unwrap_or(rings.len() - 1);
            own[k].push(h);
        }
        for ((_, mut ring), hs) in rings.into_iter().zip(own) {
            for k in 0..hs.len() {
                let all: Vec<V> = ring.iter().chain(hs[k..].iter().flatten()).map(|x| x.p).collect();
                let mut from = ring.len() as u32;
                let ids: Vec<u32> = (0..from).collect();
                let mut rest: Vec<Vec<u32>> = hs[k..].iter().map(|h| { let l = (from..from + h.len() as u32).collect(); from += h.len() as u32; l }).collect();
                let hole = rest.remove(0);
                let (hm, best) = reach(&all, &ids, &hole, &rest);
                let h = &hs[k];
                let mut out = ring[..best].to_vec();
                let (near, off) = (ring[best], h[hm]);
                let bridge = (near.v != off.v).then(|| self.edge());
                if let Some([x, _]) = bridge {
                    out.push(Node { end: x, ..near });
                }
                out.extend((0..h.len()).map(|i| h[(hm + i) % h.len()]));
                if let Some([_, y]) = bridge {
                    out.push(Node { end: y, ..off });
                }
                out.extend_from_slice(&ring[best..]);
                ring = out;
            }
            self.clip(ring);
        }
    }
}

fn shape(ring: &[Node], i: usize) -> f64 {
    let n = ring.len();
    let (j, k) = ((i + n - 1) % n, (i + 1) % n);
    let (a, b, c) = (ring[j].p, ring[i].p, ring[k].p);
    let turn = cr(a, b, c);
    let wide = far(a, b).max(far(b, c)).max(far(a, c));
    if turn <= wide * 1e-13 {
        return -1.0;
    }
    let (lo, hi) = ([0, 1].map(|x| a[x].min(b[x]).min(c[x])), [0, 1].map(|x| a[x].max(b[x]).max(c[x])));
    let blocked = ring.iter().any(|q| {
        let r = q.p;
        r[0] >= lo[0] && r[0] <= hi[0] && r[1] >= lo[1] && r[1] <= hi[1] && r != a && r != b && r != c && cr(a, b, r) >= 0.0 && cr(b, c, r) >= 0.0 && cr(c, a, r) >= 0.0
    });
    if blocked { -1.0 } else { turn / wide }
}

fn last(ring: &[Node]) -> usize {
    let n = ring.len();
    let turn = |i: &usize| {
        let (a, b, c) = (ring[(i + n - 1) % n].p, ring[*i].p, ring[(i + 1) % n].p);
        cr(a, b, c) / far(a, b).max(far(b, c)).max(far(a, c)).max(1e-300)
    };
    let flat = (0..n).min_by(|a, b| turn(a).abs().total_cmp(&turn(b).abs())).unwrap_or(0);
    if turn(&flat).abs() < 1e-6 {
        return flat;
    }
    (0..n).max_by(|a, b| turn(a).total_cmp(&turn(b)).then(b.cmp(a))).unwrap_or(0)
}

fn holds(ring: &[Node], q: V) -> bool {
    let n = ring.len();
    (0..n).filter(|i| {
        let (a, b) = (ring[*i].p, ring[(i + 1) % n].p);
        (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
    }).count() % 2 == 1
}

fn loops(at: &dyn Fn(u32) -> V, rim: &[Rim]) -> Vec<Vec<Node>> {
    let mut by: Vec<(u32, usize)> = rim.iter().enumerate().map(|(i, r)| (r.a, i)).collect();
    by.sort_unstable();
    let (mut used, mut out) = (vec![false; rim.len()], Vec::new());
    for s in 0..rim.len() {
        let (mut l, mut e) = (Vec::new(), s);
        while !used[e] {
            used[e] = true;
            let r = &rim[e];
            l.push(Node { v: r.a, end: r.end, p: at(r.a) });
            let from = by.partition_point(|x| x.0 < r.b);
            let can: Vec<usize> = by[from..].iter().take_while(|x| x.0 == r.b).map(|x| x.1).filter(|i| !used[*i] || *i == s).collect();
            let (o, back) = (at(r.b), at(r.a));
            let turn = |i: &usize| {
                let (d, q) = ([back[0] - o[0], back[1] - o[1]], at(rim[*i].b));
                let f = [q[0] - o[0], q[1] - o[1]];
                let w = -engine_core_base::fm::atan2(d[0] * f[1] - d[1] * f[0], d[0] * f[0] + d[1] * f[1]);
                if w <= 0.0 { w + std::f64::consts::TAU } else { w }
            };
            let Some(best) = (if can.len() == 1 { Some(can[0]) } else { can.into_iter().min_by(|a, b| turn(a).total_cmp(&turn(b)).then(a.cmp(b))) }) else { break };
            e = best;
        }
        if !l.is_empty() {
            out.push(l);
        }
    }
    out
}
