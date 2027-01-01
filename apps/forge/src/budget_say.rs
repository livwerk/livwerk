use crate::budget::Want;
use crate::glb_pic::Pic;
use crate::stage::{Obj, Stage, Tex};
use crate::{budget_draw as draw, budget_tex as tex, budget_tris as tris, cam, color, view};
use engine_api::{ApiError, Value, json};
use std::collections::BTreeMap;

pub fn many(n: f64) -> String {
    if n >= 1e6 { format!("{:.2}M", n / 1e6) } else if n >= 1e4 { format!("{:.1}K", n / 1e3) } else { format!("{n:.0}") }
}

fn ranked(mut l: Vec<(String, f64)>) -> Vec<(String, f64, f64)> {
    let all: f64 = l.iter().map(|x| x.1).sum::<f64>().max(1e-9);
    l.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    l.into_iter().map(|(n, x)| (n, x, x / all)).collect()
}

fn lists(st: &Stage, ids: &[String], pic: Pic) -> [Vec<(String, f64, f64)>; 3] {
    let per = |f: &dyn Fn(&Obj) -> f64| ranked(ids.iter().map(|i| (i.clone(), f(&st.objs[i]))).collect());
    [per(&|o| (o.mesh.nt() * o.copies()) as f64), per(&|o| draw::draws(o) as f64), ranked(tex::used(st, ids).into_keys().map(|n| { let x = tex::memory(&st.texs[&n], pic); (n, x) }).collect())]
}

pub fn most(st: &Stage, ids: &[String], pic: Pic) -> Value {
    let [t, d, x] = lists(st, ids, pic);
    let tell = |l: Vec<(String, f64, f64)>| -> Value { l.into_iter().take(5).filter(|x| x.2 >= 0.01).map(|(n, _, k)| (n, json!((k * 1000.0).round() / 1000.0))).collect::<serde_json::Map<_, _>>().into() };
    json!({"tris": tell(t), "draws": tell(d), "tex": tell(x)})
}

pub fn stuck(st: &Stage, ids: &[String], want: &Want, now: &[f64; 4], pictures: f64, pic: Pic) -> (Vec<String>, Vec<String>) {
    let over = want.over(now);
    let [by_tris, by_draws, by_tex] = lists(st, ids, pic);
    let wide: BTreeMap<&String, f64> = ids.iter().map(|i| (i, tris::spread(&st.objs[i]))).collect();
    let whole = wide.values().sum::<f64>().max(1e-9);
    let pct = |x: f64| if x >= 0.1 { format!("{:.0}%", x * 100.0) } else { format!("{:.1}%", x * 100.0) };
    let head = |l: &[(String, f64, f64)]| l.iter().take(3).map(|(n, _, k)| format!("{n} {}", pct(*k))).collect::<Vec<_>>().join(", ");
    let (mut why, mut cut) = (Vec::new(), Vec::new());
    if over[0] {
        why.push(format!("Cannot reduce below {} triangles; budget: {}. Largest contributors: {}", many(now[0]), many(want.most[0]), head(&by_tris)));
    }
    if over[1] {
        why.push(format!("Cannot merge below {:.0} draw calls; budget: {:.0}. Largest contributors: {}", now[1], want.most[1], head(&by_draws)));
    }
    if over[2] {
        why.push(format!("Texture memory {:.1} MB; budget: {:.1} MB. Largest contributors: {}", now[2] / 1e6, want.most[2] / 1e6, head(&by_tex)));
    }
    if over[3] {
        why.push(format!("File {:.2} MB; budget: {:.2} MB. Textures: {}; meshes, transforms and animation: {}", now[3] / 1e6, want.most[3] / 1e6, pct(pictures / now[3]), pct(1.0 - pictures / now[3])));
    }
    if over[0] || over[3] && pictures < now[3] * 0.5 {
        let need = if over[0] { now[0] - want.most[0] } else { now[0] * (1.0 - want.most[3] / now[3]) };
        let mut l: Vec<(f64, String)> = by_tris.iter().filter(|x| x.2 > 0.03).map(|(n, t, k)| {
            let (o, w) = (&st.objs[n], wide[n] / whole);
            let each = o.mesh.nt() as f64;
            let text = if o.copies() > 1 {
                let left = o.copies() as f64 - (need / each).ceil();
                let way = if left >= 1.0 { format!("Reduce to {left:.0} objects") } else { "Removing all would still exceed the budget".to_string() };
                format!("{n}: {} objects, {each:.0} triangles each, {} of triangles and {} of surface area. {way}", o.copies(), pct(*k), pct(w))
            } else {
                format!("{n}: {}, {} of triangles and {} of surface area{}", many(*t), pct(*k), pct(w), if o.mesh.skinned() { " (rigged; automatic reduction stops at one quarter)" } else { "" })
            };
            (k * (k / w.max(1e-4)).sqrt().min(30.0), text)
        }).collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0));
        let many_of: Vec<&(String, f64, f64)> = by_tris.iter().filter(|x| st.objs[&x.0].copies() > 50).collect();
        let (all, top) = (many_of.iter().map(|x| x.1).sum::<f64>(), many_of.iter().map(|x| x.1).fold(0.0, f64::max));
        if top < need && all > need {
            let n: usize = many_of.iter().map(|x| st.objs[&x.0].copies()).sum();
            cut.push(format!("Reduce the {n} grouped objects to about {:.0} total (including {})", n as f64 * (1.0 - need / all), many_of[0].0));
        }
        cut.extend(l.into_iter().take(3).map(|x| x.1));
    }
    if over[1] {
        cut.extend(by_draws.iter().filter(|x| x.1 > 1.0).take(3).map(|(n, d, _)| {
            let o = &st.objs[n];
            let sheer = o.mesh.mats.iter().filter(|m| st.mat(m).alpha != crate::stage::Alpha::Opaque).count();
            format!("{n}: {d:.0} draws, one per material{}", if sheer > 0 { format!(", including {sheer} transparent or masked materials that cannot merge") } else { String::new() })
        }));
        let single = by_draws.iter().filter(|x| x.1 <= 1.0).count() as f64;
        if single > want.most[1] {
            cut.push(format!("{single:.0} objects require separate draws (rigged, rotating or physics objects cannot merge). Remove unused joints or reduce variety"));
        }
    }
    (why, cut)
}

pub fn compare(was: (&Stage, &[String]), now: (&Stage, &[String]), cell: u32) -> Result<Tex, ApiError> {
    let build = |x: (&Stage, &[String])| crate::scene::RScene::build(x.0, x.1, &BTreeMap::new());
    let (a, b) = (build(was), build(now));
    let cam = cam::named("iso", a.lo, a.hi, 1.0)?;
    let gap = 4;
    let mut img = Tex::new(cell * 2 + gap, cell, true);
    img.px.fill(255);
    for (k, sc) in [&a, &b].into_iter().enumerate() {
        let px = view::render(sc, &cam, cell, cell, 2, view::Mode::Shaded);
        for (i, c) in px.iter().enumerate() {
            img.put(k as u32 * (cell + gap) + i as u32 % cell, i as u32 / cell, [color::to_byte(c[0]), color::to_byte(c[1]), color::to_byte(c[2]), 255]);
        }
    }
    Ok(img)
}
