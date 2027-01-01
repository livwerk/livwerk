use crate::ask::{r, rv};
use crate::digest::{Hash, Sink};
use crate::ink;
use crate::panel::{self, Look, Scene};
use crate::reel_out::paste;
use crate::space::{World, bare};
use crate::stage::{Stage, Tex};
use engine_api::{Value, json};
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

pub struct Side<'a> {
    pub st: &'a Stage,
    pub w: &'a World,
}

type Row = (u128, V3, V3, Vec<u32>);

fn rows(w: &World) -> BTreeMap<&str, Row> {
    let mut by: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    (0..w.nodes.len()).for_each(|i| by.entry(w.name(i)).or_default().push(i as u32));
    by.into_iter().map(|(n, l)| {
        let (lo, hi) = crate::ask::span(w, &l);
        let mut h = Hash::default();
        for i in &l {
            let p = &w.nodes[*i as usize].put;
            h.word(p.s.tris.len() as u32);
            for q in p.s.tris.iter().step_by((p.s.tris.len() / 64).max(1)) {
                q.iter().for_each(|v| (0..3).for_each(|k| h.word(((p.x.point(*v)[k] - lo[k]) * 5e3).round() as i32 as u32)));
            }
        }
        (n, (h.end(), lo, hi, l))
    }).collect()
}

fn folded(l: Vec<(String, Value)>) -> Value {
    let mut out: Vec<(String, String, Value, usize)> = Vec::new();
    for (n, v) in l {
        let plain = n.split('.').map(bare).collect::<Vec<_>>().join(".");
        match out.iter_mut().find(|x| x.0 == plain) {
            Some(x) => x.3 += 1,
            None => out.push((plain, n, v, 1)),
        }
    }
    let many = out.len();
    let mut l: Vec<Value> = out.into_iter().take(16).map(|(p, n, v, c)| { let who = if c > 1 { format!("{p}×{c}") } else { n }; if v.is_null() { json!(who) } else { json!([who, v]) } }).collect();
    if many > 16 {
        l.push(json!(format!("{} more", many - 16)));
    }
    json!(l)
}

#[derive(Default)]
pub struct Found {
    pub plus: Vec<(String, Value)>,
    pub minus: Vec<(String, Value)>,
    pub moved: Vec<(String, Value)>,
    pub changed: Vec<(String, Value)>,
    tint: [BTreeMap<u32, V3>; 2],
    near: Option<(V3, V3)>,
}

pub fn shapes(w: &World) -> BTreeMap<String, String> {
    rows(w).into_iter().map(|(n, r)| (n.to_string(), format!("{:?}", sub(r.2, r.1).map(|x| (x * 1e4).round() as i64)))).collect()
}

pub fn find(old: &Side, new: &Side) -> Found {
    let (a, b) = (rows(old.w), rows(new.w));
    let (mut plus, mut minus, mut moved, mut changed) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut tint = [BTreeMap::<u32, V3>::new(), BTreeMap::new()];
    let mut near: Option<(V3, V3)> = None;
    let mut mark = |side: usize, l: &Row, c: V3| {
        l.3.iter().for_each(|i| drop(tint[side].insert(*i, c)));
        near = Some(near.map_or((l.1, l.2), |n| (vmin(n.0, l.1), vmax(n.1, l.2))));
    };
    for (n, x) in &b {
        match a.get(n) {
            None => {
                plus.push((n.to_string(), Value::Null));
                mark(1, x, [0.10, 0.62, 0.24]);
            }
            Some(o) if o.0 != x.0 => {
                let (p, q) = (sub(o.2, o.1), sub(x.2, x.1));
                let same = dist(p, q) <= 1e-4;
                changed.push((n.to_string(), if same { Value::Null } else { json!({"was": rv(p), "now": rv(q)}) }));
                if same && dist(o.1, x.1) > 1e-4 {
                    moved.push((n.to_string(), json!(sub(x.1, o.1).map(r))));
                }
                mark(1, x, [0.95, 0.45, 0.05]);
                mark(0, o, [0.95, 0.45, 0.05]);
            }
            Some(o) if dist(o.1, x.1) > 1e-4 => {
                moved.push((n.to_string(), json!(sub(x.1, o.1).map(r))));
                mark(1, x, [0.12, 0.38, 0.92]);
                mark(0, o, [0.12, 0.38, 0.92]);
            }
            _ => {}
        }
    }
    for (n, x) in a.iter().filter(|x| !b.contains_key(x.0)) {
        minus.push((n.to_string(), Value::Null));
        mark(0, x, [0.86, 0.08, 0.10]);
    }
    let mut whole: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    moved.iter().for_each(|(n, v): &(String, Value)| whole.entry(crate::space::root(n).to_string()).or_default().push(v.clone()));
    for (head, l) in whole {
        let all = b.keys().filter(|n| crate::space::root(n) == head).count();
        if all > 1 && l.len() == all && l.iter().all(|v| *v == l[0]) {
            moved.retain(|x| crate::space::root(&x.0) != head);
            moved.push((head, l[0].clone()));
        }
    }
    Found { plus, minus, moved, changed, tint, near }
}

pub fn compare(old: &Side, new: &Side, sc: [&crate::scene::RScene; 2]) -> (Value, Tex) {
    let f = find(old, new);
    let pic = draw(old, new, sc, &f);
    (json!({"added": folded(f.plus), "removed": folded(f.minus), "moved": folded(f.moved), "changed": folded(f.changed)}), pic)
}

pub fn draw(old: &Side, new: &Side, sc: [&crate::scene::RScene; 2], f: &Found) -> Tex {
    let (tint, near) = (&f.tint, f.near);
    let (lo, hi) = near.unwrap_or((new.w.lo, new.w.hi));
    let pad = [dist(lo, hi) * 0.25 + 0.02; 3];
    let (lo, hi) = (vmax(sub(lo, pad), vmin(old.w.lo, new.w.lo)), vmin(add(hi, pad), vmax(old.w.hi, new.w.hi)));
    let (cw, ch) = (598, 430);
    let mut img = Tex::new(1200, ch * 2 + 4, true);
    img.px.fill(250);
    let (cam, close) = panel::eye(&Look { st: new.st, w: new.w, sc: sc[1], lo, hi }, None, cw as f32 / ch as f32);
    for (k, (s, name)) in [(old, "Before"), (new, "After")].into_iter().enumerate() {
        let look = Look { st: s.st, w: s.w, sc: sc[k], lo, hi };
        let x = k as u32 * (cw + 4);
        paste(&mut img, &panel::titled(panel::shaded(&look, &cam, close, cw, ch, crate::view::Mode::Shaded), name), x, 0);
        let hot = &tint[k];
        let t = Scene { look: &look, own: None, off: Vec::new() }.paint(&cam, close, cw, ch, None, &|i| hot.get(&i).copied().unwrap_or([0.55, 0.57, 0.6]));
        paste(&mut img, &panel::titled(t, if k == 0 { "Before: red = removed" } else { "After: green = added, orange = changed, blue = moved" }), x, ch + 4);
    }
    ink::line(&mut img, [600.0, 0.0], [600.0, (ch * 2 + 4) as f32], 1.0, ink::DARK);
    img
}
