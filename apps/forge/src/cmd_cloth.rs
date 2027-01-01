use crate::args;
use crate::cloth::{Band, Bead, Cloth, Cut, Fill, Mess, edge, run, seam};
use crate::cloth_make::{Shot, make};
use crate::cloth_net::{Net, Rail, Run};
use crate::cloth_patch::Shape;
use crate::cloth_shirr::Shirr;
use crate::cloth_touch::Field;
use crate::cmd_mesh::brief;
use crate::stage::{Obj, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

fn pair(a: &Value, key: &str, default: V2) -> Result<V2, ApiError> {
    match args::floats(a, key)[..] {
        [] if a[key].is_null() => Ok(default),
        [x] if x >= 0.0 => Ok([x; 2]),
        [x, y] if x >= 0.0 && y >= 0.0 => Ok([x, y]),
        _ => Err(args::bad(key, "must be a number or [across, down]", &a[key])),
    }
}

fn side(v: &Value, who: &str) -> Result<String, ApiError> {
    v.as_u64().map(|k| k.to_string()).or_else(|| v.as_str().filter(|s| SIDES.contains(s)).map(str::to_string)).ok_or_else(|| args::bad(who, "edge must be top, right, bottom or left; free outlines use a segment number", v))
}

fn shape(a: &Value, k: usize) -> Result<Option<Shape>, ApiError> {
    if a["outline"].is_null() {
        return Ok(None);
    }
    let outline = args::v2s(a, "outline", 3)?;
    let cuts: Vec<usize> = if a["cuts"].is_array() { args::floats(a, "cuts").iter().map(|x| *x as usize).collect() } else { (0..outline.len()).collect() };
    if cuts.len() < 2 || cuts.windows(2).any(|w| w[0] >= w[1]) || cuts.iter().any(|c| *c >= outline.len()) {
        return Err(args::bad("cuts", format!("panel {k} needs at least two increasing outline point numbers"), &a["cuts"]));
    }
    if crate::sew_panel::area(&outline) > 0.0 {
        return Err(args::bad("outline", format!("panel {k} is wound the wrong way: clockwise with y up"), &a["outline"]));
    }
    Ok(Some(Shape { outline, cuts, place: args::place(a)?, wrap: pair(a, "wrap", [0.0; 2])?, grade: pair(a, "grade", [1.0; 2])? }))
}

fn list(a: &Value) -> &[Value] {
    a.as_array().map_or(&[], |l| l.as_slice())
}

fn cloth(a: &Value) -> Result<Cloth, ApiError> {
    let bend = pair(a, "bend", [4e-5, 4e-5])?;
    let pull = pair(a, "pull", [2e4, 2e4])?;
    Ok(Cloth { weight: args::pos(a, "weight", 0.3)?, pull: pull.map(|x| x.max(1.0)), shear: args::pos(a, "shear", 60.0)?, bend: bend.map(|x| x.max(1e-8)), thick: args::pos(a, "thick", 0.008)?, grip: args::f(a, "grip", 0.3).max(0.0) })
}

fn grid_counts(size: V2, cell: f32) -> Vec<usize> {
    let n = size.map(|x| ((x / cell).round() as usize + 1).max(4));
    vec![n[0], n[1], n[0], n[1]]
}

fn slot(v: &Value) -> usize {
    v.as_u64().map_or_else(|| v.as_str().and_then(|s| SIDES.iter().position(|x| *x == s)).unwrap_or(0), |k| k as usize)
}

fn cut(a: &Value, k: usize) -> Result<Cut, ApiError> {
    let cell = args::pos(a, "cell", 0.012)?;
    let shape = shape(a, k)?;
    let size = match &shape {
        Some(s) => { let b = s.outline.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])])); [b.1[0] - b.0[0], b.1[1] - b.0[1]] }
        None => pair(a, "size", [0.0, 0.0])?,
    };
    if size[0] < cell * 4.0 || size[1] < cell * 4.0 || size[0] * size[1] / (cell * cell) > 600_000.0 {
        return Err(args::bad("size", format!("panel {k} needs [width, length] in meters, giving at least 4 and at most 600,000 cells"), &a["size"]));
    }
    let bands = list(&a["bands"]).iter().map(|b| Ok(Band { side: side(&b["side"], "bands")?, wide: args::pos(b, "width", 0.05)?, weight: args::pos(b, "weight", 1.0)?, bend: args::pos(b, "bend", 1.0)?, roll: args::f(b, "roll", 0.0), stitch: args::f(b, "stitch", 0.0) })).collect::<Result<_, ApiError>>()?;
    let beads = list(&a["beads"]).iter().map(|b| Ok(Bead { at: pair(b, "at", [0.0; 2])?, kg: args::pos(b, "weight", 0.02)?, wide: args::pos(b, "width", 0.02)? })).collect::<Result<_, ApiError>>()?;
    let g = &a["shirr"];
    let shirr = if g.is_null() { None } else if shape.is_none() { return Err(args::bad("shirr", "Only panels with an outline can be gathered", g)); } else { Some(Shirr { side: args::u(g, "side", 0) as usize, each: args::pos(g, "each", 0.006)?, fade: args::pos(g, "fade", 0.08)?, to: args::pos(g, "to", 0.6)?.clamp(0.1, 1.0), deep: args::f(g, "depth", 1.0).max(0.0), seed: args::u(g, "seed", 1) }) };
    let m = &a["mess"];
    let mess = Mess { loose: args::f(m, "loose", 0.0), loose_size: pair(m, "loose_size", [0.12, 0.5])?, crease: args::f(m, "crease", 0.0), crease_size: args::pos(m, "crease_size", 0.09)?, full: pair(a, "full", [0.0; 2])?, seed: args::u(m, "seed", 1) };
    Ok(Cut { name: args::s(a, "name", &format!("s{k}")).to_string(), size, cell, cloth: cloth(&a["cloth"])?, first: if shape.is_some() { Vec::new() } else { args::v3s(a, "line", 2)? }, down: norm_or(args::v3(a, "down", [0.0, -1.0, 0.0])?, [0.0, -1.0, 0.0]), bands, beads, mess, mat: args::s(a, "mat", "cloth").to_string(), tris: args::u(a, "tris", 20_000).max(200) as usize, turn: args::b(a, "turn", false), counts: shape.as_ref().map_or_else(|| grid_counts(size, cell), |s| s.counts(cell)), shape, shirr })
}

fn settle(ctx: &mut engine_api::Ctx, a: &Value) -> Result<Value, ApiError> {
    let st = stage(ctx);
    let id = args::s(a, "id", "").to_string();
    let mut cuts = list(&a["sheets"]).iter().enumerate().map(|(k, s)| cut(s, k)).collect::<Result<Vec<Cut>, _>>()?;
    if cuts.is_empty() {
        return Err(args::bad("sheets", "needs at least one cloth", &a["sheets"]));
    }
    let names: Vec<String> = cuts.iter().map(|c| c.name.clone()).collect();
    let find = |v: &Value, who: &str| v.as_u64().map(|x| x as usize).or_else(|| v.as_str().and_then(|s| names.iter().position(|c| c == s))).filter(|k| *k < names.len()).ok_or_else(|| args::bad(who, "must name the cloth or give its index", v));
    let sewn = list(&a["seams"]).iter().map(|s| Ok((find(&s["from"], "seams")?, slot(&s["side"]), find(&s["to"], "seams")?, slot(&s["on"])))).collect::<Result<Vec<_>, ApiError>>()?;
    for _ in 0..cuts.len() * 2 {
        for (p, i, q, j) in &sewn {
            let (Some(m), Some(n)) = (cuts[*p].counts.get(*i).copied(), cuts[*q].counts.get(*j).copied()) else { return Err(args::bad("seams", "refers to an edge that does not exist", &a["seams"])) };
            let most = match (cuts[*p].shape.is_some(), cuts[*q].shape.is_some()) { (true, true) => m.max(n), (true, false) => n, _ => m };
            if cuts[*p].shape.is_some() {
                cuts[*p].counts[*i] = most;
            }
            if cuts[*q].shape.is_some() {
                cuts[*q].counts[*j] = most;
            }
        }
    }
    let mut net = Net::new();
    for c in &cuts {
        c.lay(&mut net).map_err(ApiError::bad_args)?;
    }
    for (s, (p, _, q, _)) in list(&a["seams"]).iter().zip(&sewn) {
        let turn = args::b(s, "turn", cuts[*p].shape.is_some() && cuts[*q].shape.is_some());
        seam(&mut net, (*p, &side(&s["side"], "seams")?), (*q, &side(&s["on"], "seams")?), turn).map_err(ApiError::bad_args)?;
    }
    for f in list(&a["fills"]) {
        let between = [find(&f["between"][0], "fills")?, find(&f["between"][1], "fills")?];
        let same = { let (p, q) = (&net.sheets[between[0]], &net.sheets[between[1]]); p.w == q.w && p.h == q.h && p.patch.is_none() && q.patch.is_none() };
        if !same {
            return Err(args::bad("fills", "needs two cloths of the same size and cell", f));
        }
        Fill { between, loft: args::pos(f, "loft", 0.04)?, firm: args::pos(f, "firm", 3000.0)?, lump: args::f(f, "lump", 0.2), lump_size: args::pos(f, "lump_size", 0.25)?, edge: args::pos(f, "edge", 0.08)?, flange: args::f(f, "flange", 0.0).max(0.0), shear: args::pos(f, "shear", 0.6)? }.stuff(&mut net, args::u(f, "seed", 1));
    }
    for r in list(&a["holds"]) {
        let k = find(&r["sheet"], "holds")?;
        let hops = list(&r["hops"]).iter().map(|x| Ok((args::f(x, "t", 0.0), args::v3(x, "by", [0.0; 3])?))).collect::<Result<Vec<_>, ApiError>>()?;
        if hops.len() > 1 {
            let part = pair(r, "part", [0.0, 1.0])?;
            let who = edge(&net, k, &side(&r["side"], "holds")?).map_err(ApiError::bad_args)?;
            net.rails.push(Rail::grab(who, part, hops, args::f(r, "until", f32::MAX)));
            continue;
        }
        if r["keys"].is_null() || cuts[k].shape.is_some() {
            let who = edge(&net, k, &side(&r["side"], "holds")?).map_err(ApiError::bad_args)?;
            let stay = who.iter().map(|i| net.point(*i as usize)).collect::<Vec<V3>>();
            let until = args::f(r, "until", f32::MAX);
            let keys = list(&r["keys"]).iter().map(|x| Ok((args::f(x, "t", 0.0), args::v3s(x, "line", 2)?))).collect::<Result<Vec<_>, ApiError>>()?;
            net.rails.push(if keys.is_empty() { Rail { who, keys: vec![(0.0, stay)], hops: Vec::new(), from: 0.0, until } } else { Rail::of(who, &keys, until) });
            continue;
        }
        let keys = list(&r["keys"]).iter().map(|x| Ok((args::f(x, "t", 0.0), args::v3s(x, "line", 2)?))).collect::<Result<Vec<_>, ApiError>>()?;
        if keys.is_empty() || keys.windows(2).any(|w| w[0].0 >= w[1].0) {
            return Err(args::bad("holds", "keys needs at least one entry with increasing t", r));
        }
        let s = &net.sheets[k];
        let rows = (args::f(r, "depth", 0.0) / s.dv).round() as usize + 1;
        let rail = Rail::new(s, &side(&r["side"], "holds")?, rows, &keys, cuts[k].down, args::f(r, "until", f32::MAX));
        net.rails.push(rail);
    }
    let mut fields = Vec::new();
    for s in list(&a["stops"]) {
        let (name, grip) = s.as_str().map_or_else(|| (args::s(s, "id", ""), args::f(s, "grip", 1.0)), |n| (n, 1.0));
        let o = st.obj(name)?;
        let m = o.whole();
        let tris: Vec<[V3; 3]> = (0..m.nt()).map(|t| m.tri_pos(t)).collect();
        if tris.is_empty() {
            return Err(args::bad("stops", format!("contains {name}, which has no triangles"), s));
        }
        let mut f = Field::new(&tris, args::pos(s, "cell", 0.01)?, 0.04, grip);
        (f.soft, f.brush) = (args::f(s, "soft", 0.0).max(0.0), args::f(s, "brush", 0.0).max(0.0));
        f.path = list(&s["path"]).iter().map(|x| Ok((args::f(x, "t", 0.0), args::v3(x, "at", [0.0; 3])?))).collect::<Result<_, ApiError>>()?;
        fields.push(f);
    }
    let seconds = args::pos(a, "seconds", 6.0)?.min(120.0);
    let mut o = Run { dt: args::pos(a, "step", 0.001)?.clamp(1e-4, 5e-3), damp: args::f(a, "damping", 1.1).max(0.0), calm: args::f(a, "calm", 1.2).max(0.0), gravity: args::f(a, "gravity", 9.81), gust: args::f(a, "gust", 0.0), gust_end: args::f(a, "gust_end", 2.0), ground: a["ground"].as_f64().map(|x| x as f32), most: 3.0, rests: Vec::new() };
    let keep: Vec<(f32, String)> = list(&a["keep"]).iter().map(|k| (args::f(k, "t", seconds), args::s(k, "as", "").to_string())).collect();
    let keep = if keep.is_empty() { vec![(seconds, String::new())] } else { keep };
    let base = keep.iter().position(|k| k.1.is_empty()).ok_or_else(|| args::bad("keep", "needs one entry without as, used as the base shape", &a["keep"]))?;
    o.rests = keep.iter().map(|k| k.0).collect();
    let (shots, r) = run(&mut net, &fields, &o, seconds, &keep.iter().map(|k| k.0).collect::<Vec<_>>()).map_err(ApiError::bad_args)?;
    let shots: Vec<Shot> = shots.into_iter().zip(&keep).map(|(pos, k)| Shot { name: k.1.clone(), pos }).collect();
    let m = make(&cuts, &net.sheets, &net.patches, &shots, base, &net.nap);
    for c in &cuts {
        st.mats.entry(c.mat.clone()).or_insert_with(|| crate::stage::Mat { two_sided: true, ..Default::default() });
    }
    let info = brief(&id, &m);
    let keys: Vec<&str> = m.morphs.iter().map(|k| k.name.as_str()).collect();
    let out = json!({"id": id, "object": info, "points": net.n(), "steps": r.steps, "speed_m_s": r.speed, "strain_p99": r.strain, "inside": r.inside, "keys": keys});
    st.objs.insert(id, Obj::new(m));
    Ok(out)
}

pub fn register(reg: &mut Registry) {
    reg.command("garment.settle", "把裁好的布片放下去、挂起来、叠起来,按真实的重量和软硬落到静止:经纬抗拉、抗剪、抗弯,布和布、布和东西都不穿;吊着的边可以按时间走一条路线。同一次里存下几个时刻,都写成同一套顶点:没写 as 的是基本形状,写了 as 的是形态键", |ctx, a| settle(ctx, a))
        .arg("id", "string", "结果的物体名")
        .arg("sheets", "{name?: string, size?: [number, number], line?: [number, number, number][], down?: [number, number, number], outline?: [number, number][], cuts?: number[], at?: [number, number, number], rot?: [number, number, number], wrap?: number | [number, number], grade?: number | [number, number], cell?: number, cloth?: {weight?: number, bend?: number | [number, number], shear?: number, pull?: number | [number, number], thick?: number, grip?: number}, bands?: {side: \"top\" | \"right\" | \"bottom\" | \"left\" | number, width: number, weight?: number, bend?: number, roll?: number, stitch?: number}[], beads?: {at: [number, number], weight: number, width?: number}[], full?: number | [number, number], mess?: {loose?: number, loose_size?: [number, number], crease?: number, crease_size?: number, seed?: number}, mat?: string, tris?: number, turn?: boolean, shirr?: {side: number, to: number, each?: number, fade?: number, depth?: number, seed?: number}}[]", "布片。长方形写 size = [宽, 长] 米;line = 上边一开始摆成的线,down = 从上边往下的方向。任意外形写 outline、cuts、at、rot、wrap,和 garment.sew 一样,边按 cuts 编号;wrap 写 [上, 下] = 一开始弯成上小下大的筒(喇叭裙);grade 小于 1 = 比样子小,靠弹力绷住(pull 调低才拉得开)。cloth:weight 公斤/平方米,bend 抗弯 [横, 竖] 牛·米,shear 抗剪、pull 抗拉 牛/米,thick 层和层隔多厚(米,不小于 cell 的七成),grip 摩擦系数。bands = 沿一条边的折边:weight、bend 是几倍,roll = 自己往背面卷的弯度(1/米),stitch = 缝线压进去多深(米)。beads = 缝在里面的配重(公斤)。full = 比样子大出几成;mess:loose = 经线长短不匀(几成),crease = 布上原有的弯(1/米)。正面在 line 方向 × down 方向的反面,turn = 翻过来。shirr = 沿第 side 段边抽褶:收短到 to 成,每 each 米一个小褶,往下 fade 米里两两并成大褶、化开;这条边用 holds 摆成收短后的平滑线,不要自己画波浪")
        .opt("holds", "{sheet: string | number, side: \"top\" | \"right\" | \"bottom\" | \"left\" | number, depth?: number, keys?: {t: number, line: [number, number, number][]}[], hops?: {t: number, by: [number, number, number]}[], part?: [number, number], until?: number}[]", "[]", "抓住的边:只写边 = 一直停在一开始的地方;keys 里每个时刻摆成哪条线,中间平滑过去;hops = 半路伸手抓住它当时在的地方,再一起挪这么多,part = 只抓这条边的哪一段(0 … 1);until 之后松手")
        .opt("seams", "{from: string | number, side: string | number, to: string | number, on: string | number, turn?: boolean}[]", "[]", "缝在一起的边;turn = 对边倒着缝(两片都是任意外形时缺省就是)")
        .opt("fills", "{between: [string | number, string | number], loft: number, firm?: number, lump?: number, lump_size?: number, edge?: number, flange?: number, shear?: number, seed?: number}[]", "[]", "两片之间的填充:loft 自然厚度(米),firm 每压一米多大压强(帕/米),lump 厚薄不匀几成,edge 边上多宽薄下去,flange = 最外一圈缝成平边多宽,shear = 上下两层错开的阻力是压缩的几成")
        .opt("stops", "(string | {id: string, grip?: number, cell?: number, soft?: number, brush?: number, path?: {t: number, at: [number, number, number]}[]})[]", "[]", "挡住布的物体(要封闭);path = 各时刻挪开多少,中间平滑过去;soft = 软的垫芯,每压一米多大压强(帕/米),越压越硬;brush = 它蹭过的绒毛倒多少")
        .opt("ground", "number", "没有", "地面高度")
        .opt("seconds", "number", "6", "一共走几秒")
        .opt("step", "number", "0.001", "一步几秒")
        .opt("damping", "number", "1.1", "空气阻尼(1/秒)")
        .opt("calm", "number", "1.2", "每个 keep 之前几秒加大阻尼停稳")
        .opt("gravity", "number", "9.81", "重力")
        .opt("gust", "number", "0", "开头轻轻晃几下的加速度(米/秒²)")
        .opt("gust_end", "number", "2", "晃到第几秒")
        .opt("keep", "{t: number, as?: string}[]", "最后一刻", "存哪几个时刻;正好一条不写 as")
        .ret("{id: string, object: {id: string, verts: number, tris: number, size: [number, number, number]}, points: number, steps: number, speed_m_s: number, strain_p99: number, inside: number, keys: string[]}")
        .example(r#"{"id": "towel", "ground": 0, "sheets": [{"size": [0.4, 0.7], "line": [[-0.2, 0.5, 0], [0.2, 0.5, 0]], "cloth": {"weight": 0.4}}]}"#);
}
