use crate::bool_isect::{P3, cross, dot, sub};

pub struct Net {
    pub pos: Vec<P3>,
    pub tri: Vec<[u32; 3]>,
    pub pair: Vec<u32>,
    pub tag: Vec<u32>,
    pub hot: Vec<bool>,
    pub dead: Vec<bool>,
    pub head: Vec<u32>,
}

pub enum Knot {
    Two(u32),
    Three(u32, u32),
}

pub fn next(h: u32) -> u32 {
    if h % 3 == 2 { h - 2 } else { h + 1 }
}

pub fn prev(h: u32) -> u32 {
    if h % 3 == 0 { h + 2 } else { h - 1 }
}

pub fn area(p: [P3; 3]) -> P3 {
    cross(sub(p[1], p[0]), sub(p[2], p[0]))
}

pub fn len(a: P3) -> f64 {
    dot(a, a).sqrt()
}

impl Net {
    pub fn new(pos: Vec<P3>, tri: Vec<[u32; 3]>, pair: Vec<u32>, tag: Vec<u32>, hot: Vec<bool>) -> Net {
        let n = tri.len();
        let mut net = Net { head: vec![u32::MAX; pos.len()], pos, tri, pair, tag, hot, dead: vec![false; n] };
        let (mut seen, mut used) = (vec![false; n * 3], vec![false; net.pos.len()]);
        for h in 0..n as u32 * 3 {
            if seen[h as usize] {
                continue;
            }
            let (fan, v) = (net.fan(h), net.a(h));
            fan.iter().for_each(|x| seen[*x as usize] = true);
            if used[v as usize] {
                net.rename(&fan);
            } else {
                used[v as usize] = true;
                net.head[v as usize] = h;
            }
        }
        net
    }

    pub fn a(&self, h: u32) -> u32 {
        self.tri[h as usize / 3][h as usize % 3]
    }

    pub fn b(&self, h: u32) -> u32 {
        self.a(next(h))
    }

    pub fn at(&self, v: u32) -> P3 {
        self.pos[v as usize]
    }

    pub fn alive(&self, h: u32) -> bool {
        !self.dead[h as usize / 3]
    }

    pub fn twin(&self, h: u32) -> u32 {
        self.pair[h as usize]
    }

    pub fn long(&self, h: u32) -> f64 {
        len(sub(self.at(self.a(h)), self.at(self.b(h))))
    }

    pub fn corners(&self, t: u32) -> [P3; 3] {
        self.tri[t as usize].map(|v| self.at(v))
    }

    pub fn live(&self) -> impl Iterator<Item = u32> + '_ {
        (0..self.tri.len() as u32).filter(|t| !self.dead[*t as usize])
    }

    pub fn fan(&self, h: u32) -> Vec<u32> {
        let (mut out, mut x) = (vec![h], self.twin(prev(h)));
        while x != h {
            out.push(x);
            x = self.twin(prev(x));
        }
        out
    }

    pub fn normal(&self, v: u32) -> P3 {
        let mut n = [0.0; 3];
        for h in self.fan(self.head[v as usize]) {
            let (p, q, r) = (self.at(v), self.at(self.b(h)), self.at(self.a(prev(h))));
            let (e, f, c) = (sub(q, p), sub(r, p), area([p, q, r]));
            let (l, wide) = (len(c), engine_core_base::fm::atan2(len(c), dot(e, f)));
            if l > 0.0 {
                (0..3).for_each(|k| n[k] += c[k] / l * wide);
            }
        }
        crate::bool_isect::norm(n)
    }

    fn link(&mut self, a: u32, b: u32) {
        self.pair[a as usize] = b;
        self.pair[b as usize] = a;
    }

    fn crown(&mut self, h: u32) {
        let t = h / 3;
        if !self.dead[t as usize] {
            (0..3).for_each(|k| self.head[self.tri[t as usize][k] as usize] = t * 3 + k as u32);
        }
    }

    fn rename(&mut self, fan: &[u32]) {
        let id = self.pos.len() as u32;
        self.pos.push(self.at(self.a(fan[0])));
        self.head.push(fan[0]);
        fan.iter().for_each(|x| self.tri[*x as usize / 3][*x as usize % 3] = id);
    }

    fn part(&mut self, x: u32, y: u32) {
        let fan = self.fan(x);
        if !fan.contains(&y) {
            let v = self.a(y);
            self.head[v as usize] = y;
            self.rename(&fan);
        }
    }

    pub fn fold(&mut self, h: u32) {
        let (g, v) = (self.twin(h), self.b(h));
        let (fu, fv) = (self.fan(h), self.fan(g));
        fu.iter().for_each(|x| self.tri[*x as usize / 3][*x as usize % 3] = v);
        for e in [h, g] {
            let (p, q) = (self.twin(next(e)), self.twin(prev(e)));
            self.link(p, q);
            self.dead[e as usize / 3] = true;
        }
        fu.into_iter().chain(fv).for_each(|x| self.crown(x));
    }

    pub fn flip(&mut self, h: u32) {
        let g = self.twin(h);
        let (t, s) = (h / 3 * 3, g / 3 * 3);
        let (a, b, c, d) = (self.a(h), self.b(h), self.a(prev(h)), self.a(prev(g)));
        let old = [next(h), prev(h), next(g), prev(g)];
        let new = [t + 2, s + 1, s + 2, t + 1];
        let ends = old.map(|x| { let o = self.twin(x); old.iter().position(|y| *y == o).map_or(o, |k| new[k]) });
        self.tri[t as usize / 3] = [c, d, b];
        self.tri[s as usize / 3] = [d, c, a];
        self.link(t, s);
        (0..4).for_each(|k| self.link(new[k], ends[k]));
        self.crown(t);
        self.crown(s);
    }

    pub fn knot(&self, h: u32) -> Option<Knot> {
        let g = self.twin(h);
        let v = self.b(h);
        let near = [(self.twin(prev(h)), next(h)), (next(g), self.twin(prev(g)))];
        let mut by: Vec<(u32, u32)> = self.fan(g).into_iter().filter(|f| *f != g).map(|f| (self.b(f), f)).collect();
        by.sort_unstable();
        for e in self.fan(h).into_iter().filter(|e| *e != h) {
            let w = self.b(e);
            if w == v {
                return Some(Knot::Two(e));
            }
            let from = by.partition_point(|x| x.0 < w);
            if let Some(x) = by[from..].iter().take_while(|x| x.0 == w).find(|x| !near.contains(&(e, x.1))) {
                return Some(Knot::Three(e, x.1));
            }
        }
        None
    }

    pub fn cut2(&mut self, h: u32, e: u32) {
        let g = self.twin(e);
        let (p, q) = (self.twin(h), e);
        self.link(h, g);
        self.link(p, q);
        self.part(h, q);
        self.part(g, p);
    }

    fn cut3(&mut self, h: u32, e: u32, f: u32) {
        let (h2, h3) = (f, self.twin(e));
        let (p1, p2, p3) = (self.twin(h), self.twin(h2), e);
        let (u, v, w) = (self.a(h), self.b(h), self.b(e));
        let t = self.tri.len() as u32;
        self.tri.extend([[v, u, w], [u, v, w]]);
        self.pair.extend([0; 6]);
        self.tag.extend([self.tag[h as usize / 3], self.tag[p1 as usize / 3]]);
        self.hot.extend([true; 2]);
        self.dead.extend([false; 2]);
        for (x, y) in [(t * 3, h), (t * 3 + 1, h3), (t * 3 + 2, h2), (t * 3 + 3, p1), (t * 3 + 4, p2), (t * 3 + 5, p3)] {
            self.link(x, y);
        }
        self.part(h, p3);
        self.part(h2, p1);
        self.part(h3, p2);
    }

    pub fn squash(&mut self, h: u32) {
        for _ in 0..256 {
            match self.knot(h) {
                None => return self.fold(h),
                Some(Knot::Two(e)) => self.cut2(h, e),
                Some(Knot::Three(e, f)) => self.cut3(h, e, f),
            }
        }
    }

    pub fn joined(&self, a: u32, b: u32) -> Option<u32> {
        self.fan(self.head[a as usize]).into_iter().find(|h| self.b(*h) == b)
    }

    pub fn parts(&self) -> Vec<Vec<u32>> {
        let (mut seen, mut out) = (self.dead.clone(), Vec::new());
        for t in 0..self.tri.len() {
            if seen[t] {
                continue;
            }
            seen[t] = true;
            let (mut l, mut k) = (vec![t as u32], 0);
            while k < l.len() {
                for i in 0..3 {
                    let o = self.pair[l[k] as usize * 3 + i] as usize / 3;
                    if !seen[o] {
                        seen[o] = true;
                        l.push(o as u32);
                    }
                }
                k += 1;
            }
            out.push(l);
        }
        out
    }
}
