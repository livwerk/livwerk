use super::Soup;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_trace::color;
use engine_core_trace::{Scene, Shot};
use engine_core_trace::lamps::Ready;
use engine_core_trace::mat::Alpha;
use engine_core_trace::setup::Backdrop;

pub struct Packed {
    pub pos: Vec<f32>,
    pub cuts: [u32; 4],
    pub nrm: Vec<f32>,
    pub uv: Vec<f32>,
    pub col: Vec<u32>,
    pub meta: Vec<u32>,
    pub mats: Vec<u32>,
    pub pats: Vec<u32>,
    pub texinfo: Vec<u32>,
    pub texels: Vec<u32>,
    pub lut: Vec<f32>,
    pub lamps: Vec<f32>,
    pub params: Vec<u32>,
    pub env_px: Vec<f32>,
    pub env_rows: Vec<f32>,
    pub env_cols: Vec<f32>,
    pub fogv: Vec<f32>,
    pub slot: Vec<u32>,
    pub kinds: Vec<[u32; 3]>,
    pub insts: Vec<u32>,
}

pub struct Sea {
    pool: engine_core_trace::mat::Pool,
    absorb: V3,
    sky: V3,
}

pub fn sea(sh: &Shot, sc: &Scene) -> Option<Sea> {
    let m = sc.mats.iter().find(|m| m.pool.is_some())?;
    let sky = &sh.setup.sky;
    let (mut sum, mut all) = ([0f32; 3], 0f32);
    for i in 0..512 {
        let (y, a) = ((i as f32 + 0.5) / 512.0, i as f32 * 2.399_963);
        let r = fm::sqrtf(1.0 - y * y);
        let c = sky.radiance([r * fm::cosf(a), y, r * fm::sinf(a)]).map(|x| x.min(6.0));
        (sum, all) = (madd(sum, c, y), all + y);
    }
    Some(Sea { pool: m.pool?, absorb: m.absorb, sky: mul(sum, 1.0 / all) })
}

pub struct World {
    pub lamps: Vec<f32>,
    pub params: Vec<u32>,
    pub fogv: Vec<f32>,
}

fn f(x: f32) -> u32 {
    x.to_bits()
}

fn pad<T: Copy + Default>(mut v: Vec<T>, unit: usize) -> Vec<T> {
    if v.is_empty() {
        v.resize(unit, T::default());
    }
    v
}

pub fn skins(mats: &[engine_core_trace::Mat]) -> (Vec<u32>, Vec<u32>) {
    let (mut out, mut pats) = (Vec::new(), Vec::new());
    for m in mats {
        let (mode, cut) = match m.alpha {
            Alpha::Opaque => (0, 0.0),
            Alpha::Mask(c) => (1, c),
            Alpha::Blend => (2, 0.0),
        };
        let start = pats.len() as u32 / 12;
        for l in &m.layers {
            pats.extend([f(l.color[0]), f(l.color[1]), f(l.color[2]), f(l.mix)]);
            pats.extend([f(l.scale), f(l.emit), f(l.lo), f(l.hi)]);
            pats.extend([f(l.rough), f(l.metal), f(l.kind as f32), f(l.seed as f32)]);
        }
        let tex = |t: Option<u32>| t.map(|i| i as i32).unwrap_or(-1) as u32;
        out.extend(m.base.map(f));
        out.extend([tex(m.base_tex), tex(m.normal_tex), tex(m.data_tex), tex(m.emit_tex)]);
        out.extend([mode, m.layers.len() as u32, m.hidden as u32, if m.sheer { 2 } else { m.casts as u32 }]);
        out.extend([f(cut), f(m.rough), f(m.rough_map), f(m.metal)]);
        out.extend([f(m.normal), f(m.coat), f(m.coat_rough), f(m.coat_map)]);
        out.extend([f(m.sheen[0]), f(m.sheen[1]), f(m.sheen[2]), f(m.sheen_rough)]);
        out.extend([f(m.tint[0]), f(m.tint[1]), f(m.tint[2]), f(m.emit)]);
        out.extend([f(m.emit_rgb[0]), f(m.emit_rgb[1]), f(m.emit_rgb[2]), f(m.spec)]);
        out.extend([f(m.transmit), f(m.ior), f(m.sss), f(m.sss_radius)]);
        let through = if m.sss > 0.0 { m.sss_color } else { m.tone };
        out.extend([f(through[0]), f(through[1]), f(through[2]), f(m.thin)]);
        out.extend([f(m.absorb[0]), f(m.absorb[1]), f(m.absorb[2]), f(m.env_gain)]);
        out.extend([f(m.env_spec), f(start as f32), f(m.shadow_sheer), f(m.fiber as u32 as f32)]);
        let w = m.pool.unwrap_or_default();
        out.extend([f(m.pool.is_some() as u32 as f32), f(w.foam), f(w.ripple), f(0.0)]);
        out.extend([f(m.aniso), f(m.aniso_turn), f(m.coat_even), f(m.aniso_map as u8 as f32)]);
    }
    (pad(out, 56), pad(pats, 12))
}

pub fn pack(sh: &Shot, soup: &Soup, sc: &Scene, w: u32, h: u32) -> Packed {
    let mats = &sc.mats;
    let odd = |m: u32| mats.get(m as usize).is_some_and(|m| matches!(m.alpha, Alpha::Mask(_) | Alpha::Blend) || m.hidden || !m.casts || m.sheer || m.transmit > 0.0);
    let special = |t: usize| odd(soup.mat[t]);
    let moves = |t: usize| soup.live.get(soup.obj[t] as usize).copied().unwrap_or(false);
    let mut order: Vec<usize> = Vec::with_capacity(soup.pos.len());
    let cuts = [(false, false), (false, true), (true, false), (true, true)].map(|(a, b)| {
        let was = order.len();
        order.extend((0..soup.pos.len()).filter(|t| moves(*t) == a && special(*t) == b));
        (order.len() - was) as u32
    });
    let mut p = Packed { pos: Vec::new(), cuts, nrm: Vec::new(), uv: Vec::new(), col: Vec::new(), meta: Vec::new(), mats: Vec::new(), pats: Vec::new(), texinfo: Vec::new(), texels: Vec::new(), lut: color::lut().to_vec(), lamps: Vec::new(), params: Vec::new(), env_px: Vec::new(), env_rows: Vec::new(), env_cols: Vec::new(), fogv: Vec::new(), slot: vec![0; soup.pos.len()], kinds: Vec::new(), insts: Vec::new() };
    for (k, &t) in order.iter().enumerate() {
        p.slot[t] = k as u32;
        for k in 0..3 {
            p.pos.extend([soup.pos[t][k][0], soup.pos[t][k][1], soup.pos[t][k][2], 0.0]);
            p.nrm.extend([soup.nrm[t][k][0], soup.nrm[t][k][1], soup.nrm[t][k][2], 0.0]);
            p.uv.extend(soup.uv[t][k]);
            p.col.push(u32::from_le_bytes(soup.col[t][k]));
        }
        p.meta.extend([soup.mat[t], soup.obj[t]]);
    }
    if order.is_empty() {
        p.pos = vec![0.0; 12];
        p.nrm = vec![0.0; 12];
        p.uv = vec![0.0; 6];
        p.col = vec![0; 3];
        p.meta = vec![0, 0];
        p.cuts[0] = 1;
    }
    for (i, k) in soup.kinds.iter().enumerate() {
        let own = soup.copies.iter().find(|c| c.kind == i as u32).map_or(0, |c| c.mat);
        let start = p.pos.len() as u32 / 12;
        let mut many = [0u32; 2];
        for part in [false, true] {
            for t in (0..k.pos.len()).filter(|t| odd(k.mat[*t] + own) == part) {
                for c in 0..3 {
                    p.pos.extend([k.pos[t][c][0], k.pos[t][c][1], k.pos[t][c][2], 0.0]);
                    p.nrm.extend([k.nrm[t][c][0], k.nrm[t][c][1], k.nrm[t][c][2], 0.0]);
                    p.uv.extend(k.uv[t][c]);
                    p.col.push(u32::from_le_bytes(k.col[t][c]));
                }
                p.meta.extend([k.mat[t], 0]);
                many[part as usize] += 1;
            }
        }
        p.kinds.push([start, many[0], many[1]]);
    }
    for c in &soup.copies {
        let (x, k) = (c.xf, p.kinds[c.kind as usize]);
        let rows: [[f32; 4]; 3] = core::array::from_fn(|r| [x.x[r], x.y[r], x.z[r], x.t[r]]);
        let inv = engine_core_trace::scene::inverse(&rows);
        p.insts.extend(rows.iter().chain(&inv).flatten().map(|v| f(*v)));
        p.insts.extend([if k[1] > 0 { k[0] } else { k[0] + k[1] }, k[0] + k[1], c.mat, c.obj]);
    }
    p.insts = pad(p.insts, 28);
    (p.mats, p.pats) = skins(mats);
    for t in &sc.texs {
        let (tw, th) = t.size();
        p.texinfo.extend([p.texels.len() as u32, tw, th, t.srgb() as u32]);
        for y in 0..th {
            for x in 0..tw {
                p.texels.push(u32::from_le_bytes(t.rgba(x, y)));
            }
        }
    }
    let wd = world(sh, (soup.lo, soup.hi), sc.bump, w, h, p.cuts, sea(sh, sc).as_ref());
    (p.lamps, p.params, p.fogv) = (wd.lamps, wd.params, wd.fogv);
    if let Some(e) = &sh.setup.sky.map {
        p.env_px = e.px.iter().zip(&e.share).flat_map(|(c, s)| [c[0], c[1], c[2], *s]).collect();
        p.env_rows = e.rows.clone();
        p.env_cols = e.cols.clone();
    }
    p.env_px = pad(core::mem::take(&mut p.env_px), 4);
    p.env_rows = pad(core::mem::take(&mut p.env_rows), 4);
    p.env_cols = pad(core::mem::take(&mut p.env_cols), 4);
    p.texinfo = pad(p.texinfo, 4);
    p.texels = pad(p.texels, 4);
    p
}

pub fn world(sh: &Shot, box_: (V3, V3), bump: bool, w: u32, h: u32, cuts: [u32; 4], sea: Option<&Sea>) -> World {
    let mut p = World { lamps: Vec::new(), params: Vec::new(), fogv: Vec::new() };
    let mut key = [0f32; 4];
    for l in &sh.lamps {
        match l {
            Ready::Dir { to, right, up, hx, hy, focus, e, l0 } => {
                p.lamps.extend([to[0], to[1], to[2], 0.0, right[0], right[1], right[2], *hx, up[0], up[1], up[2], *hy, l0[0], l0[1], l0[2], *focus, e[0], e[1], e[2], 0.0]);
                if key[3] == 0.0 {
                    key = [to[0], to[1], to[2], 1.0];
                }
            }
            Ready::Local { pos, e, range, radius, cos_cone, axis, shadow } => {
                p.lamps.extend([pos[0], pos[1], pos[2], 1.0, e[0], e[1], e[2], *range, axis[0], axis[1], axis[2], *cos_cone, *radius, *shadow as u32 as f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
            }
        }
    }
    let set = sh.setup;
    let c = &set.cam;
    let far = len(sub(box_.1, box_.0)) * 50.0 + 1e4;
    let v4 = |a: V3, w: f32| [f(a[0]), f(a[1]), f(a[2]), f(w)];
    p.params.extend(v4(c.pos, c.tan_half));
    p.params.extend(v4(c.fwd, c.ortho.unwrap_or(-1.0)));
    p.params.extend(v4(c.right, w as f32 / h as f32));
    p.params.extend(v4(c.up, c.aperture));
    p.params.extend([f(c.shift[0]), f(c.shift[1]), f(c.focus), f(far)]);
    p.params.extend(v4(set.sky.env[0], sh.catcher.unwrap_or(0.0)));
    p.params.extend(v4(set.sky.env[1], 0.0));
    p.params.extend(v4(set.sky.env[2], 0.0));
    let (bt, bb, bk) = match set.backdrop {
        Backdrop::Gradient(t, b) => (t, b, 0.0),
        Backdrop::Env => ([0.0; 3], [0.0; 3], 1.0),
    };
    p.params.extend(v4(bt, bk));
    p.params.extend(v4(bb, 0.0));
    p.params.extend([w, h, sh.seed, sh.bounces]);
    p.params.extend([sh.catcher.is_some() as u32, sh.backdrop as u32, sh.lamps.len() as u32, !sh.glow as u32]);
    p.params.extend([bump as u32, 0, 0, sh.sobol as u32]);
    match &set.sky.map {
        Some(e) => {
            p.params.extend([e.w as u32, e.h as u32, 1, 0]);
            p.params.extend([f(e.power), f(e.cs.0), f(e.cs.1), 0]);
        }
        None => {
            p.params.extend([1, 1, 0, 0]);
            p.params.extend([0, 0, 0, 0]);
        }
    }
    let fg = &set.fog;
    p.params.extend([f(fg.density), f(fg.start), f(fg.low), f(fg.height)]);
    p.params.extend(v4(fg.color, fg.falloff));
    p.params.extend(v4(fg.sun, fg.aniso));
    p.params.extend([f(fg.patch), f(fg.patch_size), f(set.time), f(fg.vols.len() as f32)]);
    p.params.extend(v4(fg.wind, if fg.on() { 1.0 } else { 0.0 }));
    p.params.extend(key.map(f));
    match sea {
        Some(s) => {
            let k = &s.pool;
            p.params.extend([f(k.level), f(k.span.max(1.0)), f(k.port), f(k.reach)]);
            p.params.extend(v4(add(s.absorb, k.scatter), k.ripple));
            p.params.extend(v4(k.scatter, set.open));
            p.params.extend(v4(s.sky, k.way));
        }
        None => p.params.extend([0; 16]),
    }
    p.params.extend(v4(sea.map_or([0.0; 3], |s| [s.pool.white, s.pool.strand, s.pool.thread]), sea.map_or(0.0, |s| s.pool.veil)));
    p.params.extend([f(sea.map_or(0.0, |s| s.pool.crumb)), f(sea.map_or(0.0, |s| s.pool.gloom)), f(sea.map_or(0.0, |s| s.pool.rim)), 0]);
    let at = [0, cuts[0], cuts[0] + cuts[1], cuts[0] + cuts[1] + cuts[2]];
    for k in [0, 2] {
        p.params.extend([if cuts[k] > 0 { at[k] } else { at[k + 1] }, at[k + 1]]);
    }
    for v in &fg.vols {
        p.fogv.extend([v.at[0], v.at[1], v.at[2], v.density, v.size[0], v.size[1], v.size[2], v.wisp, v.color[0], v.color[1], v.color[2], 0.0]);
    }
    p.lamps = pad(p.lamps, 20);
    p.fogv = pad(p.fogv, 12);
    p
}

pub const SAMPLE_WORD: usize = 50;
