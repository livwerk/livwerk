pub struct Kd {
    pts: Vec<[f64; 3]>,
    idx: Vec<u32>,
    nodes: Vec<Node>,
}

struct Node {
    lo: u32,
    hi: u32,
    axis: u8,
    split: f64,
    kids: Option<(u32, u32)>,
    bmin: [f64; 3],
    bmax: [f64; 3],
}

const LEAF: usize = 8;

impl Kd {
    pub fn new(pts: &[[f64; 3]]) -> Kd {
        let mut kd = Kd { pts: pts.to_vec(), idx: (0..pts.len() as u32).collect(), nodes: Vec::new() };
        if !pts.is_empty() {
            kd.build(0, pts.len());
        }
        kd
    }

    fn build(&mut self, lo: usize, hi: usize) -> u32 {
        let (mut bmin, mut bmax) = ([f64::MAX; 3], [f64::MIN; 3]);
        for &i in &self.idx[lo..hi] {
            let p = self.pts[i as usize];
            for k in 0..3 {
                bmin[k] = bmin[k].min(p[k]);
                bmax[k] = bmax[k].max(p[k]);
            }
        }
        let me = self.nodes.len() as u32;
        self.nodes.push(Node { lo: lo as u32, hi: hi as u32, axis: 0, split: 0.0, kids: None, bmin, bmax });
        if hi - lo <= LEAF {
            return me;
        }
        let ext = [bmax[0] - bmin[0], bmax[1] - bmin[1], bmax[2] - bmin[2]];
        let axis = if ext[0] >= ext[1] && ext[0] >= ext[2] { 0 } else if ext[1] >= ext[2] { 1 } else { 2 };
        let pts = &self.pts;
        self.idx[lo..hi].sort_by(|a, b| pts[*a as usize][axis].total_cmp(&pts[*b as usize][axis]).then(a.cmp(b)));
        let mid = (lo + hi) / 2;
        let split = self.pts[self.idx[mid] as usize][axis];
        let l = self.build(lo, mid);
        let r = self.build(mid, hi);
        let n = &mut self.nodes[me as usize];
        (n.axis, n.split, n.kids) = (axis as u8, split, Some((l, r)));
        me
    }

    fn box_d2(n: &Node, p: [f64; 3]) -> f64 {
        (0..3).map(|k| { let d = (n.bmin[k] - p[k]).max(p[k] - n.bmax[k]).max(0.0); d * d }).sum()
    }

    pub fn knn(&self, p: [f64; 3], k: usize) -> Vec<(f64, u32)> {
        let mut best: Vec<(f64, u32)> = Vec::with_capacity(k + 1);
        if self.nodes.is_empty() || k == 0 {
            return best;
        }
        let mut stack = vec![0u32];
        while let Some(ni) = stack.pop() {
            let n = &self.nodes[ni as usize];
            let worst = if best.len() == k { best[k - 1].0 } else { f64::MAX };
            if Self::box_d2(n, p) > worst {
                continue;
            }
            match n.kids {
                Some((l, r)) => {
                    let near_left = p[n.axis as usize] < n.split;
                    let (a, b) = if near_left { (l, r) } else { (r, l) };
                    stack.push(b);
                    stack.push(a);
                }
                None => {
                    for &i in &self.idx[n.lo as usize..n.hi as usize] {
                        let q = self.pts[i as usize];
                        let d = (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2);
                        let key = (d, i);
                        if best.len() < k || key < *best.last().expect("满了") {
                            let at = best.partition_point(|e| *e < key);
                            best.insert(at, key);
                            best.truncate(k);
                        }
                    }
                }
            }
        }
        best
    }

    pub fn within(&self, p: [f64; 3], r: f64) -> Vec<u32> {
        let mut out = Vec::new();
        if self.nodes.is_empty() {
            return out;
        }
        let r2 = r * r;
        let mut stack = vec![0u32];
        while let Some(ni) = stack.pop() {
            let n = &self.nodes[ni as usize];
            if Self::box_d2(n, p) > r2 {
                continue;
            }
            match n.kids {
                Some((l, r)) => {
                    stack.push(l);
                    stack.push(r);
                }
                None => {
                    for &i in &self.idx[n.lo as usize..n.hi as usize] {
                        let q = self.pts[i as usize];
                        if (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2) <= r2 {
                            out.push(i);
                        }
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }
}
