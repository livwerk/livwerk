use crate::audit::Issue;
use crate::cam::Cam;
use crate::color;
use crate::scene::RScene;
use crate::space::World;
use crate::stage::Tex;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::HashSet;

const HOT: [V3; 2] = [[1.0, 0.28, 0.02], [0.05, 0.35, 0.95]];

fn way(k: usize) -> V3 {
    let (az, el) = ([0.0f32, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0, 180.0][k % 8], [22.0f32, -18.0, 60.0][k / 8]);
    [fm::sinf(rad(az)) * fm::cosf(rad(el)), fm::sinf(rad(el)), fm::cosf(rad(az)) * fm::cosf(rad(el))]
}

fn aim(i: &Issue, d: V3) -> Cam {
    Cam::look(madd(i.at, d, i.reach.max(1e-3) / fm::sinf(rad(17.0))), i.at, Y, 34.0)
}

fn hot(i: &Issue) -> [HashSet<u32>; 2] {
    [0, 1].map(|k| i.hot[k].iter().copied().collect())
}

pub fn best(sc: &RScene, wd: &World, l: &[&Issue], aspect: f32) -> Vec<Cam> {
    let far = len(sub(sc.hi, sc.lo)) * 20.0 + 1000.0;
    let marks: Vec<[HashSet<u32>; 2]> = l.iter().map(|i| hot(i)).collect();
    let score = crate::par::rows(l.len() as u32 * 24, &|q| {
        let (i, k) = (l[q as usize / 24], q as usize % 24);
        let (cam, own) = (aim(i, way(k)), &marks[q as usize / 24]);
        let v = sub(i.at, cam.pos);
        let open = sc.bvh.hit(cam.pos, norm(v), 1e-4, len(v) * 0.985).is_none();
        let n = (0..18 * 26).filter(|c| {
            let (o, d) = cam.ray((c % 26) as f32 / 12.5 - 1.0, 1.0 - (c / 26) as f32 / 8.5, aspect);
            sc.bvh.first(o, d, 1e-4, far, &mut |t, u, v, _| sc.solid_at(t, u, v)).and_then(|h| wd.hit(sc, h.tri)).is_some_and(|n| own.iter().any(|w| w.contains(&n)))
        }).count();
        n + if open { 220 } else { 0 }
    });
    l.iter().enumerate().map(|(j, i)| aim(i, way((0..24).max_by_key(|k| (score[j * 24 + k], 24 - *k)).unwrap_or(0)))).collect()
}

pub fn close(sc: &RScene, wd: &World, i: &Issue, cam: &Cam, w: u32, h: u32) -> Tex {
    let (hot, aspect) = (hot(i), w as f32 / h as f32);
    let far = len(sub(sc.hi, sc.lo)) * 20.0 + 1000.0;
    let own = |tri: u32| wd.hit(sc, tri).and_then(|n| hot.iter().position(|w| w.contains(&n)));
    let sun = norm(add(add(mul(cam.right, 0.5), mul(cam.up, 0.8)), mul(cam.fwd, -0.9)));
    let one = |x: f32, y: f32| -> V3 {
        let (o, d) = cam.ray(x / w as f32 * 2.0 - 1.0, 1.0 - y / h as f32 * 2.0, aspect);
        let Some(h) = sc.bvh.first(o, d, 1e-4, far, &mut |t, u, v, _| sc.solid_at(t, u, v)) else { return [0.10, 0.11, 0.125] };
        let s = sc.surf(&h);
        let mut m = sc.shading_normal(&s);
        if dot(m, d) > 0.0 {
            m = mul(m, -1.0);
        }
        let base = sc.base(&s);
        let g = (base[0] + base[1] + base[2]) / 3.0 * 0.5 + 0.16;
        mul(own(h.tri).map_or([g; 3], |k| HOT[k]), 0.32 + 0.75 * dot(m, sun).max(0.0))
    };
    let mut t = Tex::new(w, h, true);
    for (k, c) in crate::panel::soft(w, h, &one).iter().enumerate() {
        t.put(k as u32 % w, k as u32 / w, [color::to_byte(c[0]), color::to_byte(c[1]), color::to_byte(c[2]), 255]);
    }
    crate::ink::ring(&mut t, w as f32 * 0.5, h as f32 * 0.5, h as f32 * 0.12, 2.5, crate::ink::MARK);
    t
}
