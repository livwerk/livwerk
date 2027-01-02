use crate::args;
use crate::cmd_mesh::brief;
use crate::stage::{Obj, stage};
use crate::tree::{Dice, Gaps, Grow, P, Puff, add, curve, grow, hold, prune, sites, unit};
use crate::tree_mesh::{Cell, Layer, Leaf, Stub, Tint, Twigs, Wood, cards, flecks, twigs, wood};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::{Mesh, Xf};

fn n(v: &Value, key: &str, d: f64) -> f64 {
    v[key].as_f64().unwrap_or(d)
}

fn list<const N: usize>(v: &Value, d: [f64; N]) -> [f64; N] {
    let l = v.as_array().filter(|l| l.len() == N);
    std::array::from_fn(|k| l.and_then(|l| l[k].as_f64()).unwrap_or(d[k]))
}

fn rows(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn broad(h: f64, seed: u32) -> (Vec<Vec<P>>, Vec<Puff>) {
    const LIMBS: [[P; 2]; 3] = [[[0.078, 0.453, 0.016], [0.18, 0.61, 0.055]], [[-0.07, 0.438, -0.031], [-0.156, 0.578, -0.078]], [[0.008, 0.516, 0.023], [0.016, 0.72, -0.031]]];
    const PUFFS: [[f64; 4]; 13] = [
        [0.03, 0.906, 0.0, 0.9], [0.21, 0.797, 0.063, 1.0], [-0.188, 0.781, -0.063, 1.0], [0.016, 0.766, 0.195, 0.9], [-0.016, 0.734, -0.21, 0.9], [0.336, 0.625, -0.031, 0.95], [-0.328, 0.61, 0.047, 0.95],
        [0.203, 0.61, 0.234, 0.85], [-0.203, 0.563, -0.25, 0.85], [-0.188, 0.594, 0.21, 0.8], [0.234, 0.547, -0.219, 0.8], [0.328, 0.586, 0.125, 0.75], [-0.375, 0.516, -0.094, 0.65],
    ];
    let mut r = Dice::new(seed.wrapping_add(200));
    let (s, c) = (r.roll() * std::f64::consts::TAU).sin_cos();
    let turn = |p: P| [(p[0] * c + p[2] * s) * h, p[1] * h, (p[2] * c - p[0] * s) * h];
    let mut near = |p: P, k: f64| turn(add(p, r.cube(), k));
    let top = near([0.003, 0.3125, 0.0], 0.012);
    let trunk = [turn([0.0, -0.0625, 0.0]), [0.0; 3], turn([0.008, 0.11, 0.008]), near([-0.011, 0.22, 0.003], 0.01), top];
    let limbs = LIMBS.map(|[via, to]| [top, near(via, 0.01), near(to, 0.035)]);
    let crown = PUFFS.map(|[x, y, z, q]| { let at = near([x, y, z], 0.045); let size = [0.164, 0.066, 0.156].map(|v| v * q * h); Puff { at, many: size[0] * size[1] * size[2], size, hollow: 0.35, lean: [0.0; 2] } });
    (std::iter::once(curve(&trunk, 6)).chain(limbs.iter().map(|l| curve(l, 5))).collect(), crown.into())
}

fn stems(v: &Value) -> Result<Vec<Vec<P>>, ApiError> {
    let one = |s: &Value| {
        let (path, smooth) = if s.is_array() { (s, 8.0) } else { (&s["path"], n(s, "smooth", 8.0)) };
        let pts: Option<Vec<P>> = rows(path).iter().map(|p| p.as_array().filter(|l| l.len() == 3).map(|_| list(p, [f64::NAN; 3])).filter(|p| p.iter().all(|v| v.is_finite()))).collect();
        pts.filter(|p| p.len() > 1).map(|p| curve(&p, (smooth as usize).clamp(1, 32)))
    };
    let all: Option<Vec<_>> = rows(v).iter().map(one).collect();
    all.filter(|l| !l.is_empty()).ok_or_else(|| args::bad("stems", "must be [{path: [[x, y, z], …]}, …] with at least two points each", v))
}

fn tint(v: &Value) -> Tint {
    let layers = rows(&v["layers"]).iter().map(|l| Layer { y: list(&l["y"], [0.0, 1.0]), color: list(&l["color"], [1.0; 3]), thick: n(l, "thick", 0.0), wave: list(&l["wave"], [0.0, 1.0]) }).collect();
    Tint { base: list(&v["base"], [1.0; 3]), mottle: n(v, "mottle", 0.14), layers }
}

fn rounded(mut m: Mesh, k: f32) -> Mesh {
    if k <= 0.0 || m.pos.is_empty() {
        return m;
    }
    use engine_core_mesh::v;
    let mid = v::mul(m.pos.iter().fold([0.0; 3], |s, p| v::add(s, *p)), 1.0 / m.pos.len() as f32);
    for (p, n) in m.pos.iter().zip(m.nrm.iter_mut()) {
        let out = v::norm_or(v::sub(*p, mid), v::Y);
        let own = if v::dot(*n, out) < 0.0 { v::mul(*n, -1.0) } else { *n };
        *n = v::norm_or(v::add(v::mul(out, k), v::mul(own, 1.0 - k)), out);
    }
    m
}

fn build(a: &Value) -> Result<(Mesh, Value), ApiError> {
    let (h, seed, wind) = (args::pos(a, "height", 6.0)? as f64, args::u(a, "seed", 1), args::b(a, "wind", false));
    let (limbs, tops) = broad(h, seed);
    let puff = |b: &Value| { let size: P = list(&b["size"], [0.1 * h; 3]); Puff { at: list(&b["at"], [0.0, 0.7 * h, 0.0]), size, many: n(b, "many", size[0] * size[1] * size[2]), hollow: n(b, "hollow", 0.35), lean: list(&b["lean"], [0.0; 2]) } };
    let crown = if a["crown"].is_null() { tops } else { rows(&a["crown"]).iter().map(puff).collect() };
    let g = Grow {
        seed, stems: if a["stems"].is_null() { limbs } else { stems(&a["stems"])? }, crown, points: n(a, "points", 2600.0).clamp(0.0, 40000.0), step: n(a, "step", 0.017 * h).max(0.001 * h), reach: n(a, "reach", 0.23 * h).max(0.002 * h), kill: n(a, "kill", 0.036 * h),
        pull: list(&a["pull"], [0.0, 0.06, 0.0]), wander: n(a, "wander", 0.3), base: n(a, "base", 0.027 * h), tip: n(a, "tip", 0.0035).max(1e-4), power: n(a, "power", 2.35).max(1.0), sag: n(a, "sag", 0.05),
        rough: n(a, "rough", 0.05), taper: n(a, "taper", 0.5), open: n(a, "open", 0.25), full: n(a, "full", 1.0), apart: args::u(a, "apart", 0),
        light: a["light"].is_object().then(|| { let v = &a["light"]; crate::tree_light::Light { cell: n(v, "cell", 0.045 * h).max(0.004 * h), need: n(v, "need", 0.35).clamp(0.0, 1.0), turn: n(v, "turn", 0.25) } }),
    };
    let mut nodes = grow(&g);
    let gaps = a["gaps"].is_object().then(|| { let v = &a["gaps"]; Gaps { cell: list(&v["cell"], [0.13 * h; 3]), keep: n(v, "keep", -0.24), salt: args::u(v, "salt", 17), under: n(v, "under", 0.0), lines: rows(&v["lines"]).iter().map(|l| (list(&l["at"], [0.0; 3]), unit(list(&l["way"], [0.0, 0.0, 1.0])), n(l, "wide", 0.05 * h))).collect() } });
    let clear = |p: P| gaps.as_ref().is_none_or(|g| g.open(p, seed));
    if let Some(g) = &gaps {
        prune(&mut nodes, &clear, g.under);
    }
    let claws = a["claws"].is_object().then(|| (args::u(&a["claws"], "many", 4).min(12), n(&a["claws"], "long", 0.15 * h), n(&a["claws"], "thick", 0.022 * h)));
    let stubs = rows(&a["stubs"]).iter().map(|s| Stub { high: n(s, "high", 0.2 * h), dir: list(&s["dir"], [1.0, 0.2, 0.0]), r: n(s, "r", 0.005 * h), long: n(s, "long", 0.06 * h) }).collect();
    let w = Wood { seed, fine: n(a, "fine", 1.0).clamp(0.05, 4.0), thin: n(a, "thin", 0.0), tile: n(a, "tile", 0.8).max(0.01), flare: n(a, "flare", 0.5), roots: n(a, "roots", 5.0), lobes: n(a, "lobes", 0.07), tint: tint(&a["tint"]), claws, stubs };
    let mut out = wood(&w, &nodes, args::s(a, "bark", "bark")).done(80.0, wind);
    let trunk = out.nv();
    let (l, t) = (&a["leaf"], &a["twigs"]);
    let many = n(l, "many", 3000.0).clamp(0.0, 200000.0);
    let spots = if l.is_object() { sites(&nodes, many as usize, seed, n(l, "under", 0.002 * h), n(l, "spread", 1.1), n(l, "up", 0.0), &clear) } else { Vec::new() };
    let mut count = json!({"nodes": nodes.len(), "wood": out.nt(), "leaf": 0, "twigs": 0});
    if l.is_object() {
        let cells: Vec<Cell> = rows(&l["cells"]).iter().map(|c| Cell { uv: list(&c["uv"], [0.0, 0.0, 1.0, 1.0]), size: list(&c["size"], [0.3; 2]), at: list(&c["at"], [0.0, 0.15, 0.0]), right: list(&c["right"], [1.0, 0.0, 0.0]), up: list(&c["up"], [0.0, 1.0, 0.0]) }).collect();
        let (mat, edge, share) = (args::s(l, "mat", "leaf"), n(l, "size", 0.015 * h).max(1e-3), l["share"].as_f64());
        let look = Leaf {
            seed, scale: list(&l["scale"], [0.85, 1.25]), fold: n(l, "fold", 0.12), droop: n(l, "droop", 0.18), rows: args::u(l, "rows", 2).clamp(1, 16), cross: args::b(l, "cross", false), lift: list(&l["lift"], [0.0, 0.6, 0.0]),
            dark: list(&l["dark"], [0.4 * h, 0.95 * h]), warm: n(l, "warm", 1.0), dim: n(l, "dim", 1.0), deep: n(l, "deep", 0.0), lump: n(l, "lump", 0.0), cells,
        };
        let leaf = if !look.cells.is_empty() && share.is_none() {
            cards(&look, &spots, mat)
        } else {
            let real = if look.cells.is_empty() { many * edge * edge } else { cards(&look, &spots, mat).m.area() * n(l, "cover", 0.5) };
            let colors: Vec<P> = rows(&l["colors"]).iter().map(|c| list(c, [1.0; 3])).collect();
            flecks(&spots, (share.unwrap_or(1.0) * real / (edge * edge) + 0.5).floor().min(400000.0) as usize, edge, if colors.is_empty() { &[[0.12, 0.2, 0.05], [0.24, 0.33, 0.09]] } else { &colors }, look.deep, seed, mat)
        }.done(60.0, wind);
        let leaf = rounded(leaf, n(l, "round", 0.0).clamp(0.0, 1.0) as f32);
        count["leaf"] = json!(leaf.nt());
        out.append(&leaf, Xf::ID);
    }
    if t.is_object() {
        let o = Twigs { under: n(t, "under", w.thin), wide: n(t, "wide", 1.4), most: args::u(t, "most", 3).clamp(1, 32) as usize, shortest: args::u(t, "shortest", 3) as usize, least: n(t, "least", 0.0025), step: n(t, "step", 0.0), tint: list(&t["tint"], [0.34, 0.28, 0.21]) };
        let only = (!args::b(t, "all", false) && !spots.is_empty()).then(|| hold(&nodes, &spots, o.under));
        let m = twigs(&o, &nodes, only.as_ref(), args::s(t, "mat", args::s(a, "bark", "bark"))).done(60.0, wind);
        count["twigs"] = json!(m.nt());
        out.append(&m, Xf::ID);
    }
    let many = args::u(a, "grow", 0).min(24);
    if many > 0 {
        crate::tree_age::ages(&nodes, &mut out, trunk, h, many);
    }
    Ok((out, count))
}

pub fn register(reg: &mut Registry) {
    reg.command("mesh.tree", "长一棵树(根在原点,往上长;枫、松、秃枝三个例子:livwerk help tree)。stems 画主干和大枝,crown 说树冠在哪几团,小枝自己朝树冠里长满、越往梢越细;leaf 挂叶子,claws 加露根,twigs 把细枝换成薄片(远看省面)", |ctx, a| {
        let (m, count) = build(a)?;
        let (st, id) = (stage(ctx), args::s(a, "id", ""));
        st.objs.entry(id.to_string()).or_insert_with(|| Obj::new(Mesh::new())).mesh.append(&m, args::place(a)?);
        for (k, d) in [("leaf", "leaf"), ("twigs", "")] {
            let name = args::s(&a[k], "mat", d);
            if a[k].is_object() && !name.is_empty() {
                let mut m = st.mat(name);
                m.two_sided = true;
                st.mats.insert(name.to_string(), m);
            }
        }
        let mut out = brief(id, &st.objs[id].mesh);
        out["parts"] = count;
        Ok(out)
    })
    .arg("id", "string", "物体(已有就接进去)")
    .opt("seed", "number", "1", "随机种子")
    .opt("height", "number", "6", "大致多高(米);下面没写的尺寸都按它算")
    .opt("stems", "{path: [number, number, number][], smooth?: number}[]", "主干加三根大枝", "主干和大枝经过的点。第一根是主干,后面的从离它起点最近的枝上接出来;smooth:两点之间分几段弯过去(8)")
    .opt("crown", "{at: [number, number, number], size: [number, number, number], many?: number, hollow?: number, lean?: [number, number]}[]", "十来团,阔叶树的样子", "枝叶长在哪几团:中心、半径,many 占几份,hollow 中间空多少(0.35),lean 往 x、z 倾斜多少")
    .opt("points", "number", "2600", "树冠里引着枝长的点数,越多枝越密")
    .opt("step", "number", "高 × 0.017", "每次长多长(米)")
    .opt("reach", "number", "高 × 0.23", "多远的点引得动枝(米)")
    .opt("kill", "number", "高 × 0.036", "长到离点多近就算到了(米):越小枝越密")
    .opt("pull", "[number, number, number]", "[0, 0.06, 0]", "总的往哪边长")
    .opt("wander", "number", "0.3", "弯曲")
    .opt("open", "number", "0.25", "最多拐多急(-1 … 1,越大越直)")
    .opt("apart", "number", "0", "两个分叉之间至少隔几步")
    .opt("base", "number", "高 × 0.027", "主干根部半径(米)")
    .opt("tip", "number", "0.0035", "枝梢半径(米)")
    .opt("power", "number", "2.35", "分叉后变细的快慢,越小主枝越粗")
    .opt("taper", "number", "0.5", "不分叉的地方也变细多少")
    .opt("full", "number", "1", "小于 1 时枝整体更粗")
    .opt("sag", "number", "0.05", "细枝下垂")
    .opt("rough", "number", "0.05", "枝干的起伏(米)")
    .opt("gaps", "{cell?: [number, number, number], keep?: number, under?: number, salt?: number, lines?: {at: [number, number, number], way: [number, number, number], wide?: number}[]}", "没有", "树冠里透空:按 cell 大小的团随机挖掉(keep 越大越空),lines 是能看穿的几道缝;under:多细的枝一起去掉")
    .opt("light", "{cell?: number, need?: number, turn?: number}", "没有", "枝条抢光:照不到的枝不再长、老枝枯掉,树冠里面自然空出来。need 至少要几成光(0.35),turn 往亮处拐多少(0.25),cell 算影子的格子")
    .opt("bark", "string", "\"bark\"", "枝干的材质")
    .opt("fine", "number", "1", "枝干的精细程度")
    .opt("thin", "number", "0", "比这细的枝不做成圆的(米)")
    .opt("tile", "number", "0.8", "树皮贴图几米一格")
    .opt("flare", "number", "0.5", "根部鼓出多少")
    .opt("roots", "number", "5", "根部几道棱")
    .opt("lobes", "number", "0.07", "树干不圆多少")
    .opt("tint", "{base?: [number, number, number], mottle?: number, layers?: {y: [number, number], color: [number, number, number], thick?: number, wave?: [number, number]}[]}", "略有深浅", "枝干的顶点色:layers 从 y[0] 到 y[1] 高处渐渐乘上 color(青苔、上半截发红),thick 只染比它粗的枝,wave 是边界的 [起伏, 疏密]")
    .opt("claws", "{many?: number, long?: number, thick?: number}", "没有", "露在外面的粗根")
    .opt("stubs", "{high: number, dir: [number, number, number], r?: number, long?: number}[]", "没有", "断枝茬")
    .opt("leaf", "{cells?: object[], cover?: number, mat?: string, many?: number, scale?: [number, number], under?: number, spread?: number, up?: number, cross?: boolean, rows?: number, fold?: number, droop?: number, lift?: [number, number, number], dark?: [number, number], warm?: number, dim?: number, deep?: number, lump?: number, round?: number, size?: number, colors?: [number, number, number][], share?: number}", "没有", "叶子,共 many 处。cells 给 bake.card 交回的格子就贴带镂空的叶片;不给就撒 size 大小、colors 颜色的小片(给了 share 就按叶片总面积的几成来撒,cover 填 bake.card 的 covered)。dark 是从暗到亮的高度,deep 按遮挡压暗里层,round 把叶片法线往树冠中心的外侧转几成(0.7 受光更柔和)")
    .opt("twigs", "{mat?: string, under?: number, wide?: number, most?: number, shortest?: number, least?: number, step?: number, tint?: [number, number, number], all?: boolean}", "没有", "比 under 细的枝换成薄片;缺省只留通到叶子的,all 全留")
    .opt("grow", "number", "0", "带上几个年纪的形状(形态键 grow0 … 从树苗到将近长成,最多 24);脚本里用 sprout(tree) 让它长出来")
    .opt("wind", "boolean", "false", "每个顶点带上 _SWAY(枝、叶、相位),给引擎的风用")
    .opt("at", "[number, number, number]", "[0, 0, 0]", "摆在哪")
    .opt("rot", "[number, number, number]", "[0, 0, 0]", "欧拉角(度)")
    .opt("scale", "number | [number, number, number]", "1", "放大倍数")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], parts: {nodes: number, wood: number, leaf: number, twigs: number}}")
    .example(r#"{"id": "maple", "height": 6.4, "leaf": {"many": 9000, "size": 0.09, "colors": [[0.5, 0.04, 0.02], [0.85, 0.2, 0.03]]}}"#);
}
