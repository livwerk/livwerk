use crate::motion::{GONE, Keys, Motion};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet};

const FAST: f32 = 60.0;
const SWOLLEN: f32 = 4.0;

pub struct Fault {
    pub at: f32,
    pub who: String,
    pub what: String,
}

impl Fault {
    pub fn say(&self) -> String {
        format!("{:.3} s: {} {}", self.at, self.who, self.what)
    }
}

struct Seen {
    t: f32,
    at: V3,
    size: f32,
}

#[derive(Default)]
pub struct Guard {
    seen: BTreeMap<String, Seen>,
    told: BTreeSet<String>,
    pub faults: Vec<Fault>,
}

fn span(pos: &[V3]) -> (V3, V3) {
    pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)))
}

impl Guard {
    fn note(&mut self, t: f32, who: &str, what: String) {
        if self.told.insert(who.to_string()) {
            self.faults.push(Fault { at: t, who: who.to_string(), what });
        }
    }

    fn see(&mut self, t: f32, who: &str, at: V3, size: f32) {
        if at.iter().any(|x| !x.is_finite()) || !size.is_finite() {
            return self.note(t, who, "left the numbers a computer can hold. Something is stuck inside something else at that moment: start it clear of its neighbors".into());
        }
        let Some(was) = self.seen.get(who) else {
            self.seen.insert(who.to_string(), Seen { t, at, size });
            return;
        };
        let (speed, first) = (dist(at, was.at) / (t - was.t).max(1e-6), was.size);
        self.seen.insert(who.to_string(), Seen { t, at, size: first });
        if speed > FAST {
            self.note(t, who, format!("shoots off at {speed:.0} m/s. It is pushed out of an overlap: leave a gap before it starts to move, or lower push"));
        } else if first > 1e-6 && size > first * SWOLLEN {
            self.note(t, who, format!("stretches to {:.1} times its size. Raise stiff, or hold it in fewer places", size / first));
        }
    }

    pub fn rigid(&mut self, t: f32, who: &str, x: &Xf) {
        if *x != GONE {
            self.see(t, who, x.t, 0.0);
        }
    }

    pub fn soft(&mut self, t: f32, who: &str, pos: &[V3]) {
        let (lo, hi) = span(pos);
        let bad = pos.iter().flatten().any(|x| !x.is_finite());
        self.see(t, who, if bad { [f32::NAN; 3] } else { mul(add(lo, hi), 0.5) }, pos.windows(2).map(|w| dist(w[0], w[1])).sum());
    }

    pub fn broken(&self) -> bool {
        !self.faults.is_empty()
    }
}

pub fn review<'a>(l: impl Iterator<Item = (&'a String, &'a Motion, V3)>) -> Vec<Fault> {
    let mut g = Guard::default();
    for (who, m, center) in l {
        match &m.keys {
            Keys::Rigid(k) => k.iter().enumerate().filter(|(_, x)| **x != GONE).for_each(|(i, x)| g.rigid(i as f32 / m.fps, who, &Xf::translate(x.point(center)))),
            Keys::Soft(k) => k.iter().enumerate().for_each(|(i, p)| g.soft(i as f32 / m.fps, who, p)),
            Keys::Flex(_) => {}
        }
    }
    g.faults.sort_by(|a, b| a.at.total_cmp(&b.at));
    g.faults
}
