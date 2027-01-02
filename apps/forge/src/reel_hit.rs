use crate::audit::cm;
use crate::reel_cast::Cast;
use crate::solid::{Put, Solid, solids};
use crate::stage::Stage;
use crate::touch::meet;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;
use std::sync::Arc;

const NUDGE: f32 = 0.003;

type Shapes = BTreeMap<String, (Vec<V3>, Vec<V3>)>;

pub struct Scan<'a> {
    st: &'a Stage,
    c: &'a Cast<'a>,
    rest: Vec<Vec<(Arc<Solid>, Xf)>>,
}

pub struct Now {
    pub at: Vec<Xf>,
    pub shapes: Shapes,
}

fn deep(a: &[Put], b: &[Put]) -> (f32, V3) {
    a.iter().flat_map(|x| b.iter().filter(|y| !x.apart(y, 0.0)).filter_map(move |y| meet(x, y, 0.0).map(|m| (m.deep, m.at)))).fold((0.0, [0.0; 3]), |a, b| if b.0 > a.0 { b } else { a })
}

fn span(l: &[Put]) -> f32 {
    let (a, b) = l.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), n| (vmin(a, n.lo), vmax(b, n.hi)));
    dist(a, b)
}

impl<'a> Scan<'a> {
    pub fn new(st: &'a Stage, c: &'a Cast<'a>) -> Scan<'a> {
        let rest = c.ids.iter().map(|id| {
            if st.sprays.contains_key(id) || st.pools.contains_key(id) || st.furs.contains_key(id) {
                return Vec::new();
            }
            let o = &st.objs[id];
            let parts = solids(&o.mesh, &[]);
            o.places().iter().take(200).flat_map(|x| parts.iter().flatten().map(|s| (s.clone(), *x))).take(300).collect()
        }).collect();
        Scan { st, c, rest }
    }

    pub fn now(&self, t: f32) -> Result<Now, ApiError> {
        Ok(Now { at: self.c.at(t), shapes: self.c.shapes(t)? })
    }

    pub fn puts(&self, i: usize, n: &Now) -> Vec<Put> {
        let x = n.at[i];
        if self.rest[i].is_empty() {
            return Vec::new();
        }
        if let Some((pos, _)) = n.shapes.get(&self.c.ids[i]) {
            let mut m = self.st.objs[&self.c.ids[i]].mesh.clone();
            if m.nv() == pos.len() {
                m.pos.clone_from(pos);
                return solids(&m, &[]).iter().flatten().take(300).map(|s| Put::new(s, x)).collect();
            }
        }
        self.rest[i].iter().map(|(s, p)| Put::new(s, x.mul(*p))).collect()
    }

    fn still(&self, i: usize) -> Vec<Put> {
        self.rest[i].iter().map(|(s, p)| Put::new(s, *p)).collect()
    }

    fn bounds(&self, i: usize, n: &Now) -> Option<(V3, V3)> {
        let x = n.at[i];
        if x.det().abs() < 1e-9 || self.rest[i].is_empty() {
            return None;
        }
        let over = |it: &mut dyn Iterator<Item = V3>| it.fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, p), vmax(h, p)));
        let out = match n.shapes.get(&self.c.ids[i]) {
            Some((pos, _)) => over(&mut pos.iter().map(|p| x.point(*p))),
            None => {
                let (lo, hi) = self.c.box_of(i);
                over(&mut (0..8).map(|k| x.point([0, 1, 2].map(|a| if k >> a & 1 == 0 { lo[a] } else { hi[a] }))))
            }
        };
        (out.0[0] <= out.1[0]).then_some(out)
    }

    pub fn meets(&self, a: &[usize], b: &[usize], n: &Now) -> (f32, V3) {
        let of = |l: &[usize]| l.iter().flat_map(|i| self.puts(*i, n)).collect::<Vec<Put>>();
        deep(&of(a), &of(b))
    }

    pub fn gap(&self, a: &[usize], b: &[usize], n: &Now) -> Option<crate::gap::Near> {
        let of = |l: &[usize]| l.iter().flat_map(|i| self.puts(*i, n)).collect::<Vec<Put>>();
        let (a, b) = (of(a), of(b));
        crate::gap::closest(&a.iter().collect::<Vec<_>>(), &b.iter().collect::<Vec<_>>(), f32::MAX)
    }
}

pub struct Clash {
    pub a: String,
    pub b: String,
    pub first: f32,
    pub worst: f32,
    pub deep: f32,
    pub last: f32,
    pub at: V3,
}

impl Clash {
    pub fn json(&self) -> Value {
        json!({"from": self.first, "to": self.last, "who": self.a, "into": self.b, "deep": self.deep, "deepest_at": self.worst, "point": self.at})
    }

    pub fn say(&self) -> String {
        format!("{:.2} s: {} starts to cut into {}, {} deep at {:.2} s, clear again at {:.2} s. Change its path or timing, or mark it through: true if intended", self.first, self.a, self.b, cm(self.deep), self.worst, self.last)
    }
}

pub fn clashes(st: &Stage, c: &Cast, from: f32, to: f32, fps: f32, skip: &[String]) -> Result<Vec<Clash>, ApiError> {
    let scan = Scan::new(st, c);
    let many = (((to - from) * fps).round().max(1.0) as usize).min(3600);
    let time = |k: usize| from + (to - from) * k as f32 / many as f32;
    let bare: Vec<bool> = c.ids.iter().map(|i| skip.contains(i) || i.contains(".shard.")).collect();
    let boxes: Vec<Result<(Vec<Xf>, Vec<bool>, Vec<Option<(V3, V3)>>), ApiError>> = crate::par::rows(many as u32 + 1, &|k| {
        let n = scan.now(time(k as usize))?;
        Ok((n.at.clone(), c.ids.iter().map(|i| n.shapes.contains_key(i)).collect(), (0..c.ids.len()).map(|i| scan.bounds(i, &n)).collect()))
    });
    let mut near: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (k, row) in boxes.into_iter().enumerate() {
        let (at, bent, span) = row?;
        let moved: Vec<usize> = (0..at.len()).filter(|i| (at[*i] != Xf::ID || bent[*i]) && !(bent[*i] && c.physical(*i)) && !bare[*i]).collect();
        for &i in &moved {
            let Some((lo, hi)) = span[i] else { continue };
            for j in (0..at.len()).filter(|j| *j != i && !bare[*j]) {
                if at[j] == at[i] && !bent[i] && !bent[j] || (moved.binary_search(&j).is_ok() && j < i) {
                    continue;
                }
                let Some((l, h)) = span[j] else { continue };
                if (0..3).all(|q| lo[q] <= h[q] && l[q] <= hi[q]) {
                    near.entry((i, j)).or_default().push(k);
                }
            }
        }
    }
    let ties = crate::space::Ties::new(st);
    let pairs: Vec<((usize, usize), Vec<usize>)> = near.into_iter().collect();
    let found = crate::par::rows(pairs.len() as u32, &|k| -> Result<Option<Clash>, ApiError> {
        let ((i, j), frames) = &pairs[k as usize];
        let (i, j) = (*i, *j);
        let (ra, rb) = (scan.still(i), scan.still(j));
        let (small, base) = (span(&ra).min(span(&rb)), deep(&ra, &rb).0);
        let rig = |i: usize| { let o = &st.objs[&c.ids[i]]; o.rig.as_ref().or(o.follow.as_ref().map(|f| &f.0)) };
        if base > 0.0 && rig(i).is_some() && rig(i) == rig(j) {
            return Ok(None);
        }
        let (k, more) = if ties.objs(&c.ids[i], &c.ids[j]) { (2.0, 0.12) } else { (1.4, 0.02) };
        let slack = if c.physical(i) || c.physical(j) { small * 0.1 + 0.002 } else { small * 0.04 + 0.001 };
        let limit = slack.max(base * k + small * more);
        let look = |f: usize| -> Result<(f32, V3), ApiError> {
            let mut out = scan.meets(&[i], &[j], &scan.now(time(f))?);
            for side in [-NUDGE, NUDGE] {
                if out.0 > limit {
                    let d = scan.meets(&[i], &[j], &scan.now((time(f) + side).max(0.0))?).0;
                    if d < out.0 * 0.5 { out.0 = d }
                }
            }
            Ok(out)
        };
        let step = (frames.len() / 24).max(1);
        let picks: Vec<usize> = frames.iter().copied().step_by(step).chain(frames.last().copied()).collect();
        let mut top = (0.0, 0, [0.0; 3]);
        for f in &picks {
            let (d, at) = look(*f)?;
            if d > top.0 { top = (d, *f, at) }
        }
        if top.0 <= limit {
            return Ok(None);
        }
        for f in [top.1.saturating_sub(step / 2), (top.1 + step / 2).min(many)] {
            let (d, at) = look(f)?;
            if d > top.0 { top = (d, f, at) }
        }
        let touch = (base * 1.1).max(0.0003);
        let clear = |f: usize| -> Result<bool, ApiError> { Ok(look(f)?.0 <= touch) };
        let edge = |far: usize| -> Result<usize, ApiError> {
            let (mut bad, mut ok) = (top.1, far);
            if !clear(ok)? { return Ok(ok) }
            while bad.abs_diff(ok) > 1 {
                let mid = (bad + ok) / 2;
                if clear(mid)? { ok = mid } else { bad = mid }
            }
            Ok(bad)
        };
        let run = |way: i64| -> Result<usize, ApiError> {
            let mut f = top.1 as i64;
            let stride = (step as i64).max(1);
            loop {
                let next = (f + way * stride).clamp(0, many as i64);
                if next == f || clear(next as usize)? { return Ok(next as usize) }
                f = next;
            }
        };
        let (a, b) = (edge(run(-1)?)?, edge(run(1)?)?);
        Ok(Some(Clash { a: c.ids[i].clone(), b: c.ids[j].clone(), first: time(a), worst: time(top.1), deep: top.0, last: time(b), at: top.2 }))
    });
    let mut out: Vec<Clash> = found.into_iter().collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect();
    out.sort_by(|a, b| a.first.total_cmp(&b.first).then(b.deep.total_cmp(&a.deep)));
    Ok(out)
}
