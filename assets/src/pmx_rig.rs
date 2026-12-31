use crate::pmx_read::Pmx;
use crate::rig::{Rig, RigEyes, RigIk, RigIkLink, RigMimic, RigTwist};

pub fn rig(pmx: &Pmx) -> Option<Rig> {
    let nb = pmx.bones.len();
    let bone = |i: i32| (i >= 0 && (i as usize) < nb).then_some(i as usize);
    let follows = |i: usize| pmx.bones[i].flags & 0x100 != 0 && bone(pmx.bones[i].append.0).is_some();
    let pairs: Vec<(usize, usize, [f32; 3])> = (0..nb)
        .filter(|i| !follows(*i))
        .filter_map(|i| {
            let a = pmx.bones[i].axis?;
            let ok = a.iter().all(|x| x.is_finite()) && a.iter().map(|x| x * x).sum::<f32>() > 1e-6;
            bone(pmx.bones[i].parent).filter(|p| ok && *p != i).map(|p| (p, i, a))
        })
        .collect();
    let used = |i: usize| pairs.iter().any(|p| p.0 == i || p.1 == i);
    let twists: Vec<RigTwist> = pairs
        .iter()
        .map(|&(b, t, a)| {
            let tip = (0..nb).find(|c| bone(pmx.bones[*c].parent) == Some(t) && !used(*c) && !follows(*c));
            RigTwist { bend: pmx.bones[b].name.clone(), twist: pmx.bones[t].name.clone(), axis: [a[0], a[1], -a[2]], tip: tip.map(|c| pmx.bones[c].name.clone()) }
        })
        .collect();
    let mimics: Vec<RigMimic> = (0..nb)
        .filter(|i| follows(*i) && pmx.bones[*i].append.1.is_finite() && pmx.bones[*i].append.1 != 0.0 && pmx.bones[*i].append.0 as usize != *i)
        .map(|i| RigMimic { bone: pmx.bones[i].name.clone(), source: pmx.bones[pmx.bones[i].append.0 as usize].name.clone(), ratio: pmx.bones[i].append.1 })
        .collect();
    let named = |names: &[&str]| names.iter().find(|n| pmx.bones.iter().any(|b| b.name == **n)).map(|n| n.to_string());
    let eyes = named(&["左目", "目_L"]).zip(named(&["右目", "目_R"])).map(|(l, r)| RigEyes {
        look: [l, r],
        head: [named(&["頭", "头"]).unwrap_or_default(), named(&["首"]).unwrap_or_default()],
        blink: ["まばたき", "眨眼", "blink"].iter().find(|k| pmx.morphs.iter().any(|m| m.name.eq_ignore_ascii_case(k))).map_or(String::new(), |k| k.to_string()),
    });
    let leg = |side: &str, tail: &str| Some([named(&[&format!("{side}足"), &format!("足_{tail}")])?, named(&[&format!("{side}ひざ"), &format!("ひざ_{tail}")])?, named(&[&format!("{side}足首"), &format!("足首_{tail}")])?]);
    let legs: Vec<[String; 3]> = leg("左", "L").into_iter().chain(leg("右", "R")).collect();
    let toes: Vec<String> = named(&["左つま先", "つま先_L"]).into_iter().chain(named(&["右つま先", "つま先_R"])).collect();
    let iks: Vec<RigIk> = (0..nb)
        .filter_map(|i| {
            let ik = pmx.bones[i].ik.as_ref()?;
            let target = bone(ik.target)?;
            let conv = |(lo, hi): ([f32; 3], [f32; 3])| ([-hi[0], lo[1], -hi[2]], [-lo[0], hi[1], -lo[2]]);
            let links = ik.links.iter().map(|(b, lim)| Some(RigIkLink { bone: pmx.bones[bone(*b)?].name.clone(), limit: lim.map(conv) })).collect::<Option<Vec<_>>>()?;
            (!links.is_empty() && ik.unit.is_finite()).then(|| RigIk { handle: pmx.bones[i].name.clone(), target: pmx.bones[target].name.clone(), loops: ik.loops.clamp(1, 255) as u32, unit: ik.unit, links })
        })
        .collect();
    (!twists.is_empty() || !mimics.is_empty() || eyes.is_some() || legs.len() == 2 || !iks.is_empty()).then_some(Rig { twists, mimics, eyes, legs: if legs.len() == 2 { legs } else { Vec::new() }, toes: if toes.len() == 2 { toes } else { Vec::new() }, iks })
}
