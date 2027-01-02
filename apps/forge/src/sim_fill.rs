use crate::motion::GONE;
use crate::sim::{DT, Ride, World};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_sim::fill::{fill, room};
use engine_core_sim::liquid_feel::Guests;
use engine_core_sim::wall::{Place, Wall};

impl World<'_> {
    pub fn brim(&mut self, now: &[Xf]) {
        if self.tanks.iter().all(|k| k.fills.is_empty()) {
            return;
        }
        let at: Vec<Place> = self.rides.iter().map(|r| { let x = match r { Ride::Lump(k) => self.lumps[*k].ids.first().and_then(|i| self.cast.ids.iter().position(|x| x == i)).map_or(GONE, |i| now[i]), r => self.pose(r, now) }; Place::new(x, x) }).collect();
        for k in &mut self.tanks {
            let cups: Vec<(Wall, f32)> = k.fills.iter().map(|(ids, share)| {
                let soup = ids.iter().filter_map(|id| {
                    let (i, o) = (self.cast.ids.iter().position(|x| x == id)?, self.cast.st.objs.get(id)?);
                    let m = o.whole();
                    Some((0..m.nt()).map(|t| m.tri_pos(t).map(|p| now[i].point(p))).collect::<Vec<[V3; 3]>>())
                }).flatten().collect();
                (Wall::new(soup, 1.0), *share)
            }).filter(|c| !c.0.is_empty()).collect();
            if k.auto {
                let liters: f32 = cups.iter().map(|(w, s)| room(w) * s).sum();
                let many = (6000.0 * fm::powf(liters.max(1e-9) / 0.0002, 0.38)).clamp(3000.0, 30_000.0) * k.fine;
                k.grain((fm::powf(liters.max(1e-9) / many, 1.0 / 3.0)).clamp(0.0008, 0.05));
            }
            let d = k.liquid.of.grain;
            for (w, share) in &cups {
                let walls = &self.walls;
                let clear = |p: V3| walls.iter().zip(&at).enumerate().all(|(i, (w, x))| w.is_empty() || !x.live || w.feel(i as u32, x, p, p, d * 2.0, d * 0.5).is_none_or(|t| t.gap > d * 0.45));
                let l = fill(w, *share, d, &clear);
                k.liquid.add(l.into_iter().map(|p| (p, [0.0; 3])), u32::MAX);
            }
            for i in 0..90 {
                let (lift, keep) = if i < 30 { (9.81 * DT, 0.5) } else { (0.0, 0.9) };
                k.liquid.v.iter_mut().for_each(|v| *v = mul(madd(*v, Y, lift), keep));
                k.liquid.step(DT, &self.walls, &at, self.air.ground, &mut Guests { whose: &[], bodies: &mut [] });
            }
            k.liquid.rest();
        }
    }
}
