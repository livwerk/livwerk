use crate::args;
use crate::bool_class::Op;
use crate::bool_solid::SAME;
use crate::cmd_mesh::{brief, solid};
use crate::csg::{Ask, Fail, run};
use crate::stage::stage;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};

fn torn(m: &Mesh) -> V3 {
    let w = topo::weld(&m.pos, SAME);
    let mut e: Vec<(u32, u32)> = (0..m.nt()).flat_map(|t| { let c = m.tri(t).map(|v| w.class[v]); [0, 1, 2].map(|k| (c[k].min(c[(k + 1) % 3]), c[k].max(c[(k + 1) % 3]))) }).collect();
    e.sort_unstable();
    e.chunk_by(|a, b| a == b).find(|l| l.len() != 2).map_or(m.bounds().0, |l| mul(add(m.pos[w.rep[l[0].0 as usize] as usize], m.pos[w.rep[l[0].1 as usize] as usize]), 0.5))
}

fn at(p: V3) -> String {
    format!("[{:.4}, {:.4}, {:.4}]", p[0], p[1], p[2])
}

fn fillet(ctx: &mut engine_api::Ctx, a: &Value) -> Result<Value, ApiError> {
    use crate::fillet::{Ground, along, chains, far};
    let st = stage(ctx);
    let id = args::s(a, "id", "").to_string();
    let mut m = st.obj(&id)?.mesh.clone();
    let r = match &a["r"] { Value::Array(_) => args::floats(a, "r").iter().map(|x| *x as f32).collect(), v => vec![v.as_f64().unwrap_or(0.0) as f32] };
    let most = r.iter().copied().fold(0.0, f32::max);
    if r.is_empty() || most <= 0.0 {
        return Err(ApiError::bad_args("圆角半径要是正数(米),或沿着棱的一串"));
    }
    let skin = a["skin"].as_str().map_or_else(|| m.mats.first().cloned().unwrap_or_default(), str::to_string);
    let tile = st.tiles.get(&skin).copied().unwrap_or([1.0; 2]);
    let g = Ground::new(&m);
    let l = chains(&g, args::f(a, "crease", 25.0));
    if l.is_empty() {
        return Err(ApiError::bad_args("这件没有折棱可倒:面都是圆滑接上的"));
    }
    let mut own: Vec<usize> = (0..l.len()).collect();
    if a["at"].is_array() {
        own.clear();
        for p in args::v3s(a, "at", 1)? {
            let (k, gap) = l.iter().map(|c| far(c, p)).enumerate().min_by(|x, y| x.1.total_cmp(&y.1)).unwrap_or((0, 0.0));
            if gap > most * 2.0 + 0.003 {
                let near: Vec<String> = l.iter().map(|c| c.p[c.p.len() / 2]).take(10).map(at).collect();
                return Err(ApiError::bad_args(format!("{} 附近没有棱,最近的在 {:.1} 毫米外", at(p), gap * 1000.0)).hint(format!("棱的中点:{}", near.join("、"))));
            }
            own.push(k);
        }
        own.sort_unstable();
        own.dedup();
    }
    let mut made = Vec::new();
    for k in &own {
        made.extend(along(&g, &l[*k], &r, tile, &skin).map_err(|t| ApiError::new("rim", format!("圆角 {} 毫米放不下:{} 附近的面不够宽", most * 1000.0, at(t.at))).hint(if t.most > 0.0 { format!("最多 {:.1} 毫米", most * t.most * 1000.0) } else { "这条棱太碎".into() }))?);
    }
    let done = own.len();
    crate::csg::wear(&mut m, &made, None).map_err(|p| ApiError::new("rim", format!("圆角接不上:坏在 {} 附近", at(p))))?;
    let shape = solid(&m);
    if shape["closed"] != true {
        return Err(ApiError::new("rim", format!("圆角接完不封闭:坏在 {} 附近", at(torn(&m)))).hint("半径改小一点,或者几条棱分几次写"));
    }
    let ob = st.obj_mut(&id)?;
    ob.mesh = m;
    let mut out = brief(&id, &ob.mesh);
    (out["rims"], out["solid"]) = (json!(done), shape);
    Ok(out)
}

pub fn register(reg: &mut Registry) {
    reg.command("mesh.fillet", "给实体的棱倒变半径圆角(零件的 fillet 用的):球沿着棱滚,曲面、凹角都行", fillet).inner().open();

    reg.command("mesh.boolean", "布尔:物体 id 和 with 里的物体做并(union)/ 差(subtract,id 减去 with)/ 交(intersect),结果放回 id(with 不动)。都封闭,结果就封闭:共面、贴边、相切也不破面,切过的平面重新铺成最少的三角形,接着做多少次都行;材质、贴图坐标、法线跟着各面原来的走。脚本里写 union / subtract / intersect", |ctx, a| {
        let op = match args::s(a, "op", "subtract") {
            "union" => Op::Union,
            "subtract" => Op::Subtract,
            "intersect" => Op::Intersect,
            _ => return Err(args::bad("op", "要是 \"union\"、\"subtract\" 或 \"intersect\"", &a["op"])),
        };
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        let names: Vec<String> = match &a["with"] {
            Value::Array(l) => l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
            x => x.as_str().map(str::to_string).into_iter().collect(),
        };
        let ob = st.obj(&id)?.clone();
        let back = ob.xf.inverse().unwrap_or(Xf::ID);
        let with = names.iter().map(|n| { let o = st.obj(n)?; let mut m = o.mesh.clone(); m.transform(back.mul(o.xf)); Ok(m) }).collect::<Result<Vec<Mesh>, ApiError>>()?;
        let skin = a["mat"].as_str().map_or_else(|| (if op == Op::Union { &ob.mesh } else { with.first().unwrap_or(&ob.mesh) }).mats.first().cloned().unwrap_or_default(), str::to_string);
        let tile = st.tiles.get(&skin).copied().unwrap_or([1.0; 2]);
        let ask = Ask { op, round: args::f(a, "round", 0.0).max(0.0), chamfer: args::f(a, "chamfer", 0.0).max(0.0), arcs: args::u(a, "segs", 4).clamp(1, 24) as usize, skin, tile, crease: a["crease"].as_f64().map(|x| x as f32) };
        let who = |i: usize| if i == 0 { id.as_str() } else { names[i - 1].as_str() };
        let mut open = Value::Null;
        let (mut out, told) = match run(&ob.mesh, &with, &ask) {
            Ok(r) => r,
            Err(Fail::Open(0, p)) if ask.round + ask.chamfer == 0.0 => {
                open = json!({"id": id, "at": p});
                let mut m = ob.mesh.clone();
                for b in &with {
                    m = crate::boolean::boolean(&m, b, op, ask.crease.unwrap_or(40.0)).0;
                }
                (m, Default::default())
            }
            Err(Fail::Open(i, p)) => return Err(ApiError::new("open", format!("{} 没有封口,做不了布尔:{} 附近有开口的边", who(i), at(p))).with("who", json!(i)).with("at", json!(p)).hint("先补成实心的:薄片用 mesh.solidify 加厚,轮廓首尾接上")),
            Err(Fail::Rim(p)) => {
                let fits = [0.7, 0.5, 0.35, 0.25, 0.15, 0.1, 0.05].into_iter().find(|k| run(&ob.mesh, &with, &Ask { round: ask.round * k, chamfer: ask.chamfer * k, ..ask.clone() }).is_ok());
                let size = ask.round.max(ask.chamfer);
                return Err(ApiError::new("rim", format!("切口的{} {size} 米放不下:{} 附近两条切口挨得太近或拐得太急", if ask.round > 0.0 { "倒圆" } else { "倒角" }, at(p))).with("at", json!(p)).hint(fits.map_or("这处切口太碎,不倒,或者把两件挪开一点".to_string(), |k| format!("改成 {} 放得下", (size * k * 1e5).floor() / 1e5))));
            }
        };
        if [&ob.mesh].into_iter().chain(&with).any(crate::carry::worth) {
            let mut both = ob.mesh.clone();
            with.iter().for_each(|b| both.append(b, Xf::ID));
            crate::carry::carry(&both, &mut out, &crate::carry::What::default());
        }
        let shape = solid(&out);
        if open.is_null() && !out.idx.is_empty() && shape["closed"] != true {
            let p = torn(&out);
            return Err(ApiError::new("boolean", format!("{id} 和 {} 做不出封闭的结果:坏在 {} 附近", names.join("、"), at(p))).with("at", json!(p)).hint("把其中一件挪开或放大 1 毫米以上,让它们明确地相交"));
        }
        let ob = st.obj_mut(&id)?;
        ob.mesh = out;
        let mut r = brief(&id, &ob.mesh);
        (r["cut_tris"], r["touch"], r["rims"], r["solid"]) = (json!(told.cut), json!(told.touch), json!(told.rims), shape);
        if !told.missed.is_empty() {
            r["missed"] = json!(told.missed.iter().map(|i| &names[*i]).collect::<Vec<_>>());
        }
        if !open.is_null() {
            r["open"] = open;
        }
        Ok(r)
    })
    .arg("id", "string", "被裁的物体(结果放回这里)")
    .arg("with", "string | string[]", "拿来裁的物体,几个一起给只切一次")
    .opt("op", "string", "\"subtract\"", "union / subtract / intersect")
    .opt("round", "number", "0", "切口的棱倒圆,半径几米(并的接缝填成圆角)")
    .opt("chamfer", "number", "0", "切口的棱倒角,每边几米")
    .opt("segs", "number", "4", "倒圆分几段")
    .opt("mat", "string", "拿来裁的那件的材质", "倒圆、倒角那条边用什么材质")
    .opt("crease", "number", "用原来的法线", "给了就重算法线:折角超过它的留硬边")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], cut_tris: number, touch: number, rims: number, missed?: string[], open?: {id: string, at: [number, number, number]}, solid: {closed: boolean, open_edges: number, nonmanifold_edges: number, degenerate: number, volume: number | null}}")
    .example(r#"{"id": "wall", "with": ["window", "door"], "op": "subtract", "chamfer": 0.01}"#);
}
