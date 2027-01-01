use crate::args;
use crate::crowd::{Grid, How, Kind, Land, Map, Put, Told, Turn, Way, along, choose, cover, grid};
use crate::crowd_ban::Ban;
use crate::stage::{Obj, Stage, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;

const TIERS: [(f32, f32); 3] = [(0.05, 1.0), (0.016, 0.3), (0.0, 0.07)];

struct Sort {
    name: String,
    ids: Vec<String>,
}

fn pair(a: &Value, key: &str, or: [f32; 2]) -> [f32; 2] {
    match args::floats(a, key)[..] {
        [x] => [x, x],
        [x, y, ..] => [x.min(y), x.max(y)],
        _ => a[key].as_f64().map_or(or, |x| [x as f32; 2]),
    }
}

fn sorts(st: &Stage, a: &Value) -> Result<(Vec<Sort>, Vec<Kind>), ApiError> {
    let (mut names, mut kinds) = (Vec::new(), Vec::new());
    for k in a["kinds"].as_array().into_iter().flatten() {
        let ids = if k.is_string() { vec![k.as_str().unwrap_or_default().to_string()] } else { args::strs(k, "ids") };
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for id in &ids {
            let (l, h) = st.obj(id)?.bounds();
            (lo, hi) = (vmin(lo, l), vmax(hi, h));
        }
        if ids.is_empty() || lo[0] > hi[0] {
            return Err(args::bad("kinds", "has an empty kind. Give each an object name or {ids: [names…], part: share}", k));
        }
        let low = lo[1].max(0.0) + (hi[1] - lo[1].max(0.0)) * 0.08;
        let mut foot = 0f32;
        for id in &ids {
            let o = &st.objs[id];
            for x in o.places() {
                o.mesh.pos.iter().map(|p| x.point(*p)).filter(|p| p[1] <= low && p[1] >= -0.05).for_each(|p| foot = foot.max(p[0].hypot(p[2])));
            }
        }
        names.push(Sort { name: args::s(k, "name", &ids[0]).to_string(), ids });
        kinds.push(Kind { part: args::f(k, "part", 1.0).max(0.0), lo, hi, foot: if foot > 0.0 { foot } else { ((hi[0] - lo[0]).max(hi[2] - lo[2])) * 0.5 } });
    }
    if kinds.is_empty() || kinds.iter().all(|k| k.part <= 0.0) {
        return Err(args::bad("kinds", "needs at least one kind", &a["kinds"]));
    }
    Ok((names, kinds))
}

fn how(a: &Value) -> Result<How, ApiError> {
    let turn = match &a["turn"] {
        Value::Null => if a["along"].is_object() || a["grid"].is_object() { Turn::None } else { Turn::Any },
        Value::String(s) if s == "any" => Turn::Any,
        Value::Number(n) => Turn::Step(n.as_f64().unwrap_or(90.0) as f32),
        Value::Array(_) => { let p = pair(a, "turn", [0.0; 2]); Turn::Span(p[0], p[1]) }
        Value::Bool(false) => Turn::None,
        v => return Err(args::bad("turn", "must be \"any\", a step such as 90, a range such as [-10, 10] in degrees, or false", v)),
    };
    let size = pair(a, "scale", [1.0; 2]);
    if size[0] <= 0.0 {
        return Err(args::bad("scale", "must be greater than 0", &a["scale"]));
    }
    Ok(How {
        count: a["count"].as_u64().map(|n| n as usize),
        seed: args::u(a, "seed", 1),
        gap: (!a["gap"].is_null()).then(|| pair(a, "gap", [0.0; 2])),
        size,
        turn,
        lean: args::f(a, "lean", 0.0),
        sink: args::f(a, "sink", 0.0),
        follow: args::f(a, "follow", 0.0).clamp(0.0, 1.0),
        clear: args::f(a, "clear", 0.3),
        clump: args::f(a, "clump", 0.0).max(0.0),
        loose: args::f(a, "loose", 0.0),
        skip: args::f(a, "skip", 0.0).clamp(0.0, 1.0),
    })
}

pub(crate) fn ground(st: &Stage, a: &Value) -> Result<Vec<[V3; 3]>, ApiError> {
    let mut out = Vec::new();
    for id in args::strs(a, "on") {
        let o = st.obj(&id)?;
        for x in o.places() {
            out.extend((0..o.mesh.nt()).map(|t| o.mesh.tri_pos(t).map(|p| x.point(p))));
        }
    }
    Ok(out)
}

fn spread(l: impl Iterator<Item = V2>) -> (V2, V2) {
    l.fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), p| ([a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])]))
}

pub(crate) fn ban(st: &Stage, a: &Value, lo: V2, hi: V2) -> Result<Ban, ApiError> {
    let mut b = Ban::new(lo, hi);
    let v = &a["avoid"];
    for id in args::strs(v, "ids") {
        let o = st.obj(&id)?;
        if o.inst.len() > 1 && o.mesh.nt() * o.inst.len() > 400_000 {
            let (l, h) = o.mesh.bounds();
            let (c, r) = (mul(add(l, h), 0.5), (h[0] - l[0]).min(h[2] - l[2]) * 0.4);
            o.places().iter().for_each(|x| { let p = x.point(c); b.disc([p[0], p[2]], r * len(x.x)) });
            continue;
        }
        for x in o.places() {
            (0..o.mesh.nt()).for_each(|t| b.tri(o.mesh.tri_pos(t).map(|p| { let q = x.point(p); [q[0], q[2]] })));
        }
    }
    for s in v["spots"].as_array().into_iter().flatten() {
        let n = args::floats(&json!({"n": s}), "n");
        if n.len() != 3 {
            return Err(args::bad("avoid", "spots must be [x, z, radius]", s));
        }
        b.disc([n[0], n[1]], n[2]);
    }
    for l in v["ways"].as_array().into_iter().flatten() {
        b.strip(&args::v3s(l, "path", 2)?, args::f(l, "width", 1.0) * 0.5);
    }
    Ok(b.seal())
}

fn map_of(a: &Value, lo: V2, hi: V2) -> Result<Option<Map>, ApiError> {
    let v = &a["map"];
    if v.is_null() {
        return Ok(None);
    }
    if let Some(p) = v.as_str() {
        let path = std::path::Path::new(p);
        let bytes = std::fs::read(path).map_err(|e| crate::cmd_io::io_err("read density map", path, e))?;
        let im = crate::imgfile::decode(&bytes, path).map_err(|e| ApiError::new("bad_file", e).with("path", p))?;
        let v = im.px.chunks_exact(4).map(|c| (c[0] as f32 + c[1] as f32 + c[2] as f32) / 765.0 * c[3] as f32 / 255.0).collect();
        return Ok(Some(Map { w: im.w as usize, h: im.h as usize, v, lo, hi }));
    }
    let (w, vals) = (args::u(v, "w", 0) as usize, args::floats(v, "v"));
    if w < 2 || vals.len() < w * 2 || vals.len() % w != 0 {
        return Err(args::bad("map", "must be an image path (white is dense) or {w: columns, v: [0 … 1]}", v));
    }
    Ok(Some(Map { w, h: vals.len() / w, v: vals, lo, hi }))
}

fn shortfall(want: usize, got: usize, t: &Told, h: &How) -> String {
    let g = h.gap.unwrap_or([0.0; 2]);
    let k = (got.max(1) as f32 / want as f32).sqrt();
    let wide = |x: f32| (x * k * 20.0).floor() / 20.0;
    let open = t.open.round();
    let mut s = format!("Asked for {want}, placed {got}: {open} m² is free (of {} m²; the rest is avoided, too steep or outside)", t.area.round());
    if t.tight > t.shut / 4 && g[1] > 0.0 {
        s.push_str(&format!(". The spacing [{}, {}] is too large. Use [{}, {}] or enlarge the area to about {} m²", g[0], g[1], wide(g[0]), wide(g[1]), (t.area / (k * k) as f64).round()));
    }
    s
}

fn tier(k: &Kind, x: &Xf, eye: V3) -> usize {
    let c = x.point(mul(add(k.lo, k.hi), 0.5));
    let r = dist(k.lo, k.hi) * 0.5 * len(x.x);
    let seen = r / (dist(c, eye) - r).max(0.01);
    TIERS.iter().position(|t| seen >= t.0).unwrap_or(TIERS.len() - 1)
}

fn lay(st: &mut Stage, id: &str, names: &[Sort], kinds: &[Kind], puts: &[Put], eye: Option<V3>) -> Vec<String> {
    let mut out = Vec::new();
    for (k, s) in names.iter().enumerate() {
        let mut whole = engine_core_mesh::Mesh::new();
        for o in s.ids.iter().map(|i| &st.objs[i]) {
            o.places().into_iter().for_each(|x| whole.append(&o.mesh, x));
        }
        for t in 0..TIERS.len() {
            let at: Vec<Xf> = puts.iter().filter(|p| p.kind == k && eye.map_or(0, |e| tier(&kinds[k], &p.xf, e)) == t).map(|p| p.xf).collect();
            if at.is_empty() {
                continue;
            }
            let mut name = if names.len() > 1 { format!("{id}.{}", s.name) } else { id.to_string() };
            if t > 0 { name.push_str(&format!("~{}", t + 1)); }
            while st.objs.contains_key(&name) { name.push('\''); }
            let mesh = if t > 0 { crate::thin::thin(&whole, (whole.nt() as f32 * TIERS[t].1) as usize) } else { whole.clone() };
            st.objs.insert(name.clone(), Obj { inst: at, proto: Some(s.ids[0].clone()), ..Obj::new(mesh) });
            out.push(name);
        }
    }
    out
}

pub fn register(reg: &mut Registry) {
    reg.command("scatter.crowd", "一次摆一大群:几种东西 kinds 混着摆 count 件,都是实例(一份网格,文件小、不卡)。位置现成的给 list;按规则摆四选一:on / area 铺满一片,along 沿一条路,grid 排格子,都能避开 avoid。同一个 seed 结果一样", |ctx, a| {
        let id = args::s(a, "id", "").to_string();
        let h = how(a)?;
        let st = stage(ctx);
        let (names, kinds) = sorts(st, a)?;
        let mut land = ground(st, a)?;
        let mut told = Told::default();
        let puts = if let Some(l) = a["list"].as_array() {
            l.iter().enumerate().map(|(i, p)| Ok(Put { xf: crate::cmd_inst::one(p)?, kind: p["kind"].as_u64().map_or_else(|| choose(&kinds, crate::grow::rnd(h.seed, i as u32)), |k| (k as usize).min(kinds.len() - 1)) })).collect::<Result<Vec<_>, ApiError>>()?
        } else if a["grid"].is_object() {
            let g = &a["grid"];
            let size = pair_of(g, "size")?;
            let n = |k: &str| g[k].as_u64().map(|n| n as usize);
            grid(&kinds, &h, &Grid { at: args::v3(g, "at", [0.0; 3])?, right: norm(args::v3(g, "right", X)?), up: norm(args::v3(g, "up", Y)?), n: norm(args::v3(g, "normal", Z)?), size, cols: n("cols"), rows: n("rows"), stagger: args::f(g, "stagger", 0.0) })
        } else if a["along"].is_object() {
            let w = &a["along"];
            let path = args::v3s(w, "path", 2)?;
            let sides = Some(args::floats(w, "side")).filter(|s| !s.is_empty()).unwrap_or_else(|| vec![0.0]);
            let far = sides.iter().fold(0f32, |m, s| m.max(s.abs())) + 2.0;
            let (lo, hi) = spread(path.iter().map(|p| [p[0], p[2]]));
            let b = ban(st, a, [lo[0] - far, lo[1] - far], [hi[0] + far, hi[1] + far])?;
            let tree = crate::ray::Bvh::build(&land);
            let top = land.iter().flatten().fold(f32::MIN, |m, p| m.max(p[1])) + 1.0;
            along(&kinds, &h, &Way { path, sides }, &b, &|p| {
                let k = tree.hit([p[0], top, p[2]], [0.0, -1.0, 0.0], 0.0, 1e5)?;
                let t = land[k.tri as usize];
                let n = norm_or(cross(sub(t[1], t[0]), sub(t[2], t[0])), Y);
                Some(([p[0], top - k.t, p[2]], if n[1] < 0.0 { mul(n, -1.0) } else { n }))
            })
        } else {
            let edge: Vec<V2> = match a["area"].as_array().map(|l| l.iter().all(Value::is_number)) {
                Some(true) => { let s = pair_of(a, "area")?.map(|x| x * 0.5); let c = args::v3(a, "at", [0.0; 3])?; vec![[c[0] - s[0], c[2] - s[1]], [c[0] + s[0], c[2] - s[1]], [c[0] + s[0], c[2] + s[1]], [c[0] - s[0], c[2] + s[1]]] }
                Some(false) => args::v2s(a, "area", 3)?,
                None => Vec::new(),
            };
            if land.is_empty() {
                if edge.is_empty() {
                    return Err(args::bad("on", "needs a place: on with a ground or wall object, or area with [width, depth] in meters", &a["on"]));
                }
                let (p, t) = engine_core_mesh::poly::triangulate(&edge, &[]);
                let y = args::v3(a, "at", [0.0; 3])?[1];
                land = t.iter().map(|t| t.map(|i| { let q = p[i as usize]; [q[0], y, q[1]] })).map(|t| if cross(sub(t[1], t[0]), sub(t[2], t[0]))[1] < 0.0 { [t[0], t[2], t[1]] } else { t }).collect();
            }
            let (lo, hi) = spread(land.iter().flatten().map(|p| [p[0], p[2]]));
            let b = ban(st, a, lo, hi)?;
            let m = map_of(a, lo, hi)?;
            let face = if a["face"].is_null() { None } else { Some(norm(args::v3(a, "face", Y)?)) };
            let l = Land { tris: land, slope: pair(a, "slope", [0.0, 40.0]), height: pair(a, "height", [f32::NEG_INFINITY, f32::INFINITY]), face, edge };
            let (p, t) = cover(&kinds, &h, &l, &b, m.as_ref());
            told = t;
            p
        };
        let eye = if a["eye"].is_null() { None } else { Some(args::v3(a, "eye", [0.0; 3])?) };
        let ids = lay(st, &id, &names, &kinds, &puts, eye);
        let mut n = serde_json::Map::new();
        names.iter().enumerate().for_each(|(k, s)| drop(n.insert(s.name.clone(), json!(puts.iter().filter(|p| p.kind == k).count()))));
        let tris: usize = ids.iter().map(|i| st.objs[i].mesh.nt() * st.objs[i].copies()).sum();
        let mut out = json!({"id": id, "placed": puts.len(), "kinds": n, "objects": ids, "tris": tris});
        if let Some(w) = h.count.filter(|w| puts.len() < *w) {
            out["short"] = json!(if told.area > 0.0 { shortfall(w, puts.len(), &told, &h) } else { format!("Asked for {w}, placed {}: the other positions are avoided", puts.len()) });
        }
        Ok(out)
    })
    .arg("id", "string", "这一群叫什么;几种东西各成一个物体 id.<种类名>")
    .arg("kinds", "(string | {ids: string | string[], part?: number, name?: string})[]", "摆哪几种:物体名(原点贴地);几个物体拼的一种写 {ids: […]};part = 占几份")
    .opt("list", "{at?: [number, number, number], rot?: [number, number, number], scale?: number | [number, number, number], kind?: number}[]", "", "位置清单:每件摆在哪、转几度、放大几倍、是第几种(从 0 数,不写就按份数随机)")
    .opt("count", "number", "放满为止", "摆几件")
    .opt("on", "string | string[]", "", "撒在哪些物体的面上;沿路摆时是地面(落在它上面)")
    .opt("area", "[number, number] | [number, number][]", "on 的全部", "只在这一块:[宽, 深] 或一圈 [x, z];没有 on 就当平地")
    .opt("at", "[number, number, number]", "[0, 0, 0]", "area 的中心,y 是平地的高度")
    .opt("along", "{path: [number, number, number][], side?: number | number[]}", "", "沿一条线摆,正面朝着线;side 离线几米(正负两侧,[-4, 4] 两边都有)")
    .opt("grid", "{at: [number, number, number], right: [number, number, number], up: [number, number, number], normal: [number, number, number], size: [number, number], cols?: number, rows?: number, stagger?: number}", "", "在一块平面上排格子(窗、瓦、货物):平面的中心、朝向和大小;stagger 0.5 = 隔行错半格")
    .opt("gap", "number | [number, number]", "挨着放", "隔多远(米):铺满一片是两件中心的距离,沿路和排格子是中间的空档;给两个数就在中间随机")
    .opt("scale", "number | [number, number]", "1", "放大几倍;给两个数就在中间随机")
    .opt("turn", "\"any\" | number | [number, number] | false", "铺满一片随便转,其余不转", "绕竖直方向转:any 随便、90 按档、[-10, 10] 几度到几度")
    .opt("lean", "number", "0", "随机歪几度以内")
    .opt("sink", "number", "0", "往下埋几米")
    .opt("follow", "number", "0", "0 = 竖直,1 = 顺着坡")
    .opt("slope", "[number, number]", "[0, 40]", "坡度几度到几度才放")
    .opt("height", "[number, number]", "不限", "高度多少到多少才放")
    .opt("face", "[number, number, number]", "", "放在朝这个方向的面上(墙上的藤、灯)")
    .opt("avoid", "{ids?: string[], spots?: [number, number, number][], ways?: {path: [number, number, number][], wide?: number}[]}", "", "避开:物体占的地方、[x, z, 半径]、路(线和宽)")
    .opt("clear", "number", "0.3", "离避开的东西至少几米(从自己的根部边上算)")
    .opt("map", "string | {w: number, v: number[]}", "", "密度图:图片(白的地方密,铺满整片)或一格一格的 0 … 1")
    .opt("clump", "number", "0", "一簇一簇地长:一簇约几米宽,0 = 均匀")
    .opt("loose", "number", "0", "沿路、排格子时每件随便挪几米以内")
    .opt("skip", "number", "0", "沿路、排格子时随机空掉几成")
    .opt("eye", "[number, number, number]", "", "从哪儿看:离得远的自动换成少面的一份(分三档);不写就全用原样")
    .opt("seed", "number", "1", "随机种子")
    .ret("{id: string, placed: number, kinds: Record<string, number>, objects: string[], tris: number, short?: string}")
    .example(r#"{"id": "forest", "kinds": ["pine", {"ids": "birch", "part": 0.3}], "on": "land", "count": 5000, "gap": [2, 5], "scale": [0.7, 1.4], "avoid": {"ids": ["road", "house"]}, "seed": 42}"#);
}

fn pair_of(a: &Value, key: &str) -> Result<V2, ApiError> {
    match args::floats(a, key)[..] {
        [x, y] if x > 0.0 && y > 0.0 => Ok([x, y]),
        _ => Err(args::bad(key, "must be [width, height] in meters", &a[key])),
    }
}
