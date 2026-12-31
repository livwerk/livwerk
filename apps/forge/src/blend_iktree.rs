use crate::blend_con::{Data, F_DISABLE, IkData};
use crate::blend_rig::Arm;

pub struct IkTarget {
    pub tip: usize,
    pub bone: usize,
    pub con: usize,
}

pub struct Tree {
    pub root: usize,
    pub chans: Vec<usize>,
    pub parent: Vec<i32>,
    pub targets: Vec<IkTarget>,
    pub iterations: i64,
    pub stretch: bool,
}

pub struct Spl {
    pub tip: usize,
    pub con: usize,
    pub chain: Vec<usize>,
}

pub struct Plan {
    pub trees: Vec<Tree>,
    pub splines: Vec<Spl>,
    pub spline_of: Vec<Option<usize>>,
    pub roots: Vec<Vec<usize>>,
    pub member: Vec<Vec<usize>>,
    pub spline: Vec<bool>,
}

impl Plan {
    pub fn common(&self, a: usize, b: usize) -> bool {
        self.roots[a].iter().any(|r| self.roots[b].contains(r))
    }
}

fn ik_of(a: &Arm, bone: usize) -> impl Iterator<Item = (usize, &IkData, bool)> {
    a.chans[bone].iter().flat_map(|c| c.cons.iter().enumerate()).filter_map(|(k, c)| match &c.data {
        Data::Ik(d) => Some((k, d, c)),
        _ => None,
    }).map(|(k, d, c)| (k, d, c.flag & F_DISABLE != 0))
}

fn chain(a: &Arm, tip: usize, n: i64) -> Vec<usize> {
    let mut out = vec![tip];
    while out.len() < 256 && (n <= 0 || (out.len() as i64) < n) {
        let p = a.bones[*out.last().unwrap()].parent;
        if p < 0 {
            break;
        }
        out.push(p as usize);
    }
    out
}

pub fn plan(a: &Arm) -> Plan {
    let n = a.bones.len();
    let index: std::collections::HashMap<&str, usize> = a.bones.iter().enumerate().map(|(i, x)| (x.name.as_str(), i)).collect();
    let mut roots: Vec<Vec<usize>> = vec![Vec::new(); n];
    let add = |roots: &mut Vec<Vec<usize>>, bone: usize, root: usize| {
        if !roots[bone].contains(&root) {
            roots[bone].push(root);
        }
    };
    let mut spline = vec![false; n];
    let (mut splines, mut spline_of): (Vec<Spl>, Vec<Option<usize>>) = (Vec::new(), vec![None; n]);
    for i in 0..n {
        for (k, d, disabled) in ik_of(a, i) {
            if disabled {
                continue;
            }
            let start = if d.flag & 1 != 0 { Some(i) } else { (a.bones[i].parent >= 0).then(|| a.bones[i].parent as usize) };
            let Some(start) = start else { continue };
            let ch = chain(a, start, d.rootbone);
            let root = *ch.last().unwrap();
            let tar = &a.chans[i].as_ref().unwrap().cons[k].tars[0];
            if tar.ob == a.ob && !tar.sub.is_empty() {
                if let Some(t) = index.get(tar.sub.as_str()) {
                    add(&mut roots, *t, root);
                }
            }
            for b in ch {
                add(&mut roots, b, root);
            }
        }
        if let Some(c) = &a.chans[i] {
            if c.spline_len > 0 {
                let ch = chain(a, i, c.spline_len);
                let root = *ch.last().unwrap();
                for &b in &ch {
                    add(&mut roots, b, root);
                    spline[b] = true;
                }
                let pick = c.cons.iter().position(|x| matches!(x.data, Data::SplineIk { .. }) && x.tars.first().is_some_and(|t| t.ob != 0) && x.on() && x.enforce != 0.0);
                if let Some(k) = pick {
                    if let Data::SplineIk { chainlen, .. } = &c.cons[k].data {
                        let ch = chain(a, i, (*chainlen).max(1));
                        for &b in &ch {
                            spline_of[b] = spline_of[b].or(Some(splines.len()));
                        }
                        splines.push(Spl { tip: i, con: k, chain: ch });
                    }
                }
            }
        }
    }
    let mut trees: Vec<Tree> = Vec::new();
    let mut by_root: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut flag = vec![false; n];
    for i in 0..n {
        let Some(c) = &a.chans[i] else { continue };
        let mut tip = i;
        for (k, d, disabled) in ik_of(a, i) {
            let con = &c.cons[k];
            let auto = d.flag & (1 << 2) != 0;
            if !auto && (con.tars[0].ob == 0 || (con.tars[0].ob == a.ob && con.tars[0].sub.is_empty()) || disabled) {
                continue;
            }
            if d.flag & 1 == 0 && a.bones[tip].parent >= 0 {
                tip = a.bones[tip].parent as usize;
            }
            let ch = chain(a, tip, d.rootbone);
            for b in &ch {
                flag[*b] = true;
            }
            let (root, mut seg) = (*ch.last().unwrap(), ch.len());
            let mut found = None;
            for &t in &by_root[root] {
                let mut broke = false;
                for tg in &trees[t].targets {
                    let cur = trees[t].chans[tg.tip];
                    if flag[cur] {
                        flag[cur] = false;
                    } else {
                        broke = true;
                        break;
                    }
                }
                if broke {
                    found = Some(t);
                    break;
                }
            }
            flag[tip] = false;
            let stretch = d.flag & (1 << 4) != 0;
            match found {
                None => {
                    let chans: Vec<usize> = ch.iter().rev().copied().collect();
                    let parent = (0..seg as i32).map(|x| x - 1).collect();
                    by_root[root].push(trees.len());
                    trees.push(Tree { root, chans, parent, targets: vec![IkTarget { tip: seg - 1, bone: i, con: k }], iterations: d.iterations, stretch });
                }
                Some(t) => {
                    let tr = &mut trees[t];
                    tr.iterations = tr.iterations.max(d.iterations);
                    tr.stretch = tr.stretch && !stretch;
                    let tot = tr.chans.len();
                    let size = seg.min(tot);
                    let (mut x, mut y) = (0usize, 0usize);
                    while x < size && y < tot {
                        while y < tot && tr.chans[y] != ch[seg - x - 1] {
                            y += 1;
                        }
                        if y >= tot {
                            break;
                        }
                        while x < size && y < tot && tr.chans[y] == ch[seg - x - 1] {
                            x += 1;
                            y += 1;
                        }
                    }
                    seg -= x;
                    let tipi = tot + seg - 1;
                    if seg > 0 {
                        let want = a.bones[ch[seg - 1]].parent;
                        let mut par = x as i32 - 1;
                        while (par as usize) < tot && (par < 0 || tr.chans[par as usize] as i32 != want) {
                            par += 1;
                        }
                        if par as usize == tot {
                            par = x as i32 - 1;
                        }
                        for s in 0..seg {
                            tr.chans.push(ch[seg - s - 1]);
                            tr.parent.push((tot + s) as i32 - 1);
                        }
                        tr.parent[tot] = par;
                    }
                    tr.targets.push(IkTarget { tip: tipi, bone: i, con: k });
                    by_root[root].retain(|z| *z != t);
                    by_root[root].push(t);
                }
            }
            if con.on() {
                break;
            }
        }
    }
    let mut order: Vec<usize> = Vec::new();
    for r in 0..n {
        order.extend(by_root[r].iter().copied());
    }
    let mut slot = vec![0usize; trees.len()];
    for (new, old) in order.iter().enumerate() {
        slot[*old] = new;
    }
    let mut sorted: Vec<Option<Tree>> = (0..trees.len()).map(|_| None).collect();
    for (old, t) in trees.into_iter().enumerate() {
        sorted[slot[old]] = Some(t);
    }
    let trees: Vec<Tree> = sorted.into_iter().flatten().collect();
    let mut member = vec![Vec::new(); n];
    for (t, tr) in trees.iter().enumerate() {
        for b in &tr.chans {
            member[*b].push(t);
        }
    }
    Plan { trees, roots, member, spline, splines, spline_of }
}
