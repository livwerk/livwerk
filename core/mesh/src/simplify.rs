use crate::collapse::{Cand, Cost, Net, Quad, d3, plane, qadd};
use crate::v::*;

#[derive(Clone, Debug, Default)]
pub struct Opts {
    pub target: usize,
    pub max_error: f32,
    pub endpoints: bool,
    pub locked: Vec<bool>,
    pub keep_vertices: bool,
}

pub struct Stats {
    pub tris: usize,
    pub error: f32,
    pub collapses: usize,
    pub stopped_early: bool,
}

struct Shape(Vec<Quad>);

impl Cost for Shape {
    type Plan = ();
    fn plan(&self, _: &Net, a: u32, b: u32) -> Option<(Quad, ())> {
        Some((qadd(&self.0[a as usize], &self.0[b as usize]), ()))
    }
    fn join(&mut self, _: &Net, c: &Cand, _: (), keep: u32) {
        self.0[keep as usize] = qadd(&self.0[c.a as usize], &self.0[c.b as usize]);
    }
}

impl Shape {
    fn put(&mut self, v: u32, q: &Quad) {
        self.0[v as usize] = qadd(&self.0[v as usize], q);
    }
}

pub fn simplify(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>, o: &Opts) -> Stats {
    let nv = pos.len();
    tris.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
    let mut w = Net::new(core::mem::take(pos), core::mem::take(tris), if o.locked.len() == nv { o.locked.clone() } else { vec![false; nv] });
    w.endpoints = o.endpoints;
    let mut quad = Shape(vec![[0.0; 10]; nv]);
    for tri in &w.tris {
        let p = tri.map(|v| d3(w.pos[v as usize]));
        let (e1, e2) = ([p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]], [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]]);
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l > 0.0 {
            let n = [n[0] / l, n[1] / l, n[2] / l];
            let k = plane(n, -(n[0] * p[0][0] + n[1] * p[0][1] + n[2] * p[0][2]), l * 0.5);
            for v in tri {
                quad.put(*v, &k);
                w.weight[*v as usize] += l * 0.5;
            }
        }
    }
    let mut i = 0;
    while i < w.edges.len() {
        let (a, b, t) = w.edges[i];
        let n = w.edges[i..].iter().take_while(|e| (e.0, e.1) == (a, b)).count();
        if n == 1 && let Some(k) = w.rim(a, b, t, 10.0) {
            [a, b].iter().for_each(|v| quad.put(*v, &k));
        } else if n > 2 {
            (w.locked[a as usize], w.locked[b as usize]) = (true, true);
        }
        i += n;
    }
    let live = w.tris.len();
    let done = w.collapse(&mut quad, live, o.target, o.max_error);
    let mut out: Vec<[u32; 3]> = w.tris.iter().zip(&w.alive).filter(|(_, a)| **a).map(|(t, _)| *t).collect();
    if o.keep_vertices {
        *pos = w.pos;
    } else {
        let mut map = vec![u32::MAX; nv];
        for v in out.iter_mut().flatten() {
            if map[*v as usize] == u32::MAX {
                map[*v as usize] = pos.len() as u32;
                pos.push(w.pos[*v as usize]);
            }
            *v = map[*v as usize];
        }
    }
    *tris = out;
    Stats { tris: tris.len(), error: done.error, collapses: done.collapses, stopped_early: tris.len() > o.target }
}
