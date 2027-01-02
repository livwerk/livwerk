use crate::fur::Fur;
use crate::fur_comb::{Level, many};
use engine_core_mesh::v::*;
use engine_core_trace::comb::{Plan, Pose, Root, Shape};

impl Fur {
    pub fn plan(&self, lv: &Level, (mat, obj): (u32, u32)) -> Plan {
        let w = &self.want;
        let need = lv.count.max(self.clumps).min(self.roots.len());
        let roots = self.roots[..need].iter().zip(&self.ride.list).map(|(r, a)| Root { tri: self.rest.tri(a.tri as usize).map(|v| v as u32), w: a.w, guide: r.guide, pull: r.pull, long: r.long, clump: r.clump, herd: r.herd }).collect();
        let tint = self.roots[..lv.count].iter().map(|r| { let [a, b] = r.tint; [[a[0], a[1], a[2], 0], [b[0], b[1], b[2], 0]] }).collect();
        let shape = Shape { length: w.length, half: 0.5 * w.width * lv.wide, taper: w.taper, fluff: w.fluff, frizz: w.frizz, curl: w.curl, clump: w.clump, seed: w.seed };
        Plan { segs: lv.segs, strands: lv.count as u32, clumps: self.clumps as u32, herds: self.herds as u32, guides: self.guides.len() as u32, shape, roots, tint, mat, obj, feel: w.feel }
    }

    pub fn pose(&self, pos: &[V3], t: f32, soak: &[f32]) -> Pose {
        let base = self.want.wet_at(t).clamp(0.0, 1.0);
        let nrm = self.ride.normals(pos);
        let holds = self.reins.at(pos, &nrm);
        let reins = match &self.sway {
            Some(s) => s.at(t, &holds),
            None => many(holds.len(), &|i| self.drift(&holds[i], i, self.damp(&self.reins, i, base, soak))),
        };
        Pose::new(pos, &nrm, soak, reins.into_iter(), base)
    }
}
