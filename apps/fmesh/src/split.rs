use std::collections::HashSet;

pub type Tri = [u32; 3];

#[derive(Clone, Default)]
pub struct Part {
    pub levels: Vec<Vec<Tri>>,
}

impl Part {
    pub fn verts(&self) -> HashSet<u32> {
        self.levels.iter().flatten().flatten().copied().collect()
    }
}

fn middle(p: &[[f32; 3]], t: &Tri) -> [f32; 3] {
    std::array::from_fn(|k| (p[t[0] as usize][k] + p[t[1] as usize][k] + p[t[2] as usize][k]) / 3.0)
}

fn halves(part: &Part, p: &[[f32; 3]]) -> Option<[Part; 2]> {
    let from = part.levels.iter().find(|l| !l.is_empty())?;
    let mids: Vec<[f32; 3]> = from.iter().map(|t| middle(p, t)).collect();
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in part.verts() {
        (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[v as usize][k]), hi[k].max(p[v as usize][k])));
    }
    let mut axes = [0, 1, 2];
    axes.sort_by(|a, b| (hi[*b] - lo[*b]).total_cmp(&(hi[*a] - lo[*a])));
    for axis in axes {
        let mut at: Vec<f32> = mids.iter().map(|m| m[axis]).collect();
        at.sort_by(f32::total_cmp);
        let cut = at[at.len() / 2];
        let mut out = [Part::default(), Part::default()];
        for (k, l) in part.levels.iter().enumerate() {
            out.iter_mut().for_each(|o| o.levels.push(Vec::new()));
            for t in l {
                out[(middle(p, t)[axis] >= cut) as usize].levels[k].push(*t);
            }
        }
        if out.iter().all(|o| o.levels.iter().any(|l| !l.is_empty())) {
            return Some(out);
        }
    }
    None
}

pub fn split(whole: Part, p: &[[f32; 3]], most: usize, fits: &dyn Fn(&Part) -> bool) -> Option<Vec<Part>> {
    let (mut todo, mut out) = (vec![whole], Vec::new());
    while let Some(part) = todo.pop() {
        if fits(&part) {
            out.push(part);
        } else {
            todo.extend(halves(&part, p)?.into_iter().rev());
        }
        if todo.len() + out.len() > most {
            return None;
        }
    }
    Some(out)
}
