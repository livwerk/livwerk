use crate::photo::View;
use engine_core_mesh::v::*;
use engine_core_trace::{Camera, Frame, Setup, post};

pub struct Split {
    pub irr: Vec<V3>,
    pub behind: Vec<V3>,
}

pub fn split(fr: &mut Frame, cam: &Camera, set: &Setup, view: Option<&View>) -> Split {
    set.veil(cam, fr);
    let aspect = fr.w as f32 / fr.h as f32;
    let both = engine_core_trace::par::rows(fr.h, 0, &|row| (row as usize * fr.w as usize..(row as usize + 1) * fr.w as usize).map(|i| {
        let a = fr.alpha[i];
        let own = |b: V3| [0, 1, 2].map(|k| (fr.rgb[i][k] - b[k]).max(0.0) / fr.albedo[i][k].max(0.02));
        if a >= 1.0 || a <= 0.0 && view.is_none() {
            return ([0.0; 3], own([0.0; 3]));
        }
        let (x, y) = ((i as u32 % fr.w) as f32 + 0.5, (i as u32 / fr.w) as f32 + 0.5);
        let sy = 1.0 - y / fr.h as f32 * 2.0;
        let d = cam.ray(x / fr.w as f32 * 2.0 - 1.0, sy, aspect).1;
        match view {
            Some(v) => (mul(v.through(&cam, d, i as u32 % fr.w, row), 1.0 - a), own([0.0; 3])),
            None => {
                let b = mul(set.backdrop.at(&set.sky, d, (1.0 - sy) * 0.5), 1.0 - a);
                (b, own(b))
            }
        }
    }).collect::<Vec<(V3, V3)>>());
    let (behind, irr): (Vec<V3>, Vec<V3>) = both.into_iter().flatten().unzip();
    if view.is_some() {
        fr.rgb.iter_mut().zip(&behind).for_each(|(c, b)| *c = add(*c, *b));
    }
    Split { irr, behind }
}

pub fn clean(mut fr: Frame, cam: &Camera, set: &Setup, view: Option<&View>, strength: f32) -> Frame {
    split(&mut fr, cam, set, view);
    if strength > 0.0 {
        post::denoise(&mut fr, strength, 0);
    }
    fr
}

pub fn exposure(rgb: &[V3]) -> f32 {
    let l = |c: &V3| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let (sum, n) = rgb.iter().step_by(7).map(l).filter(|x| *x > 1e-6).fold((0f32, 0f32), |(s, n), x| (s + x.ln(), n + 1.0));
    if n == 0.0 { 1.0 } else { (0.18 / (sum / n).exp()).clamp(1e-3, 1e4) }
}
