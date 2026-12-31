use crate::color::to_byte;
use crate::stage::Tex;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

type Held = HashMap<(usize, u32), (Arc<Tex>, Arc<Tex>)>;

static HELD: LazyLock<Mutex<Held>> = LazyLock::new(Default::default);

fn half(t: &Tex) -> Tex {
    let (w, h) = ((t.w / 2).max(1), (t.h / 2).max(1));
    let lut = crate::color::lut();
    let mut out = Tex::new(w, h, t.srgb);
    for y in 0..h {
        for x in 0..w {
            let q = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| t.at(x * 2 + i, y * 2 + j));
            out.put(x, y, [0, 1, 2, 3].map(|k| if t.srgb && k < 3 { to_byte(q.iter().map(|p| lut[p[k] as usize]).sum::<f32>() * 0.25) } else { (q.iter().map(|p| p[k] as u32).sum::<u32>() / 4) as u8 }));
        }
    }
    out
}

pub fn small(t: &Arc<Tex>, level: u32) -> Arc<Tex> {
    if level == 0 || t.w < 8 || t.h < 8 {
        return t.clone();
    }
    let key = (Arc::as_ptr(t) as usize, level);
    if let Some((_, m)) = HELD.lock().ok().and_then(|h| h.get(&key).cloned()) {
        return m;
    }
    let up = small(t, level - 1);
    let m = if up.w < 8 || up.h < 8 { up } else { Arc::new(half(&up)) };
    if let Ok(mut h) = HELD.lock() {
        h.insert(key, (t.clone(), m.clone()));
    }
    m
}

pub fn clear() {
    if let Ok(mut h) = HELD.lock() {
        h.clear();
    }
}
