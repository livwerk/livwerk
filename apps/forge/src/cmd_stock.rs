use crate::args;
use crate::stage::{Stage, stage};
use crate::stock_wood::{ACROSS, ROWS, TILE, Wood, cross, mean, table};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::V3;
use std::sync::Arc;

fn three(a: &Value, k: &str, d: [f32; 3]) -> [f32; 3] {
    let v = args::floats(a, k);
    [0, 1, 2].map(|i| v.get(i).copied().unwrap_or(d[i]))
}

fn two(a: &Value, k: &str, d: [f32; 2]) -> [f32; 2] {
    let v = args::floats(a, k);
    [0, 1].map(|i| v.get(i).copied().unwrap_or(d[i]))
}

fn pairs(a: &Value, k: &str) -> Vec<[f32; 2]> {
    a[k].as_array().into_iter().flatten().filter_map(|x| Some([x[0].as_f64()? as f32, x[1].as_f64()? as f32])).collect()
}

fn rgb(a: &Value, k: &str, d: V3) -> Result<V3, ApiError> {
    args::color(a, k, [d[0], d[1], d[2], 1.0]).map(|c| [c[0], c[1], c[2]])
}

fn wood(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "").to_string();
    let tones = a["tones"].as_array().into_iter().flatten().map(|c| rgb(&json!({"c": c}), "c", [0.5; 3])).collect::<Result<Vec<_>, _>>()?;
    if tones.is_empty() {
        return Err(args::bad("tones", "needs at least one color", &a["tones"]));
    }
    let w = Wood {
        seed: args::u(a, "seed", 1),
        logs: args::u(a, "logs", 8).clamp(1, 64) as usize,
        wide: two(a, "wide", [2.6, 2.0]),
        vary: args::f(a, "vary", 0.3),
        keep: args::f(a, "keep", 0.6),
        late: three(a, "late", [0.4, 2.0, 0.4]),
        year: args::f(a, "year", 0.2),
        bands: pairs(a, "bands"),
        line: three(a, "line", [9.0, 0.5, 0.6]),
        drift: args::f(a, "drift", 0.2),
        flush: two(a, "flush", [6.0, 0.0]),
        flushed: rgb(a, "flushed", tones[0])?,
        sap: two(a, "sap", [1e6, 1.0]),
        sapwood: rgb(a, "sapwood", tones[0])?,
        pores: [three(a, "big", [4.0, 0.12, 0.26]), three(a, "small", [14.0, 0.06, 0.12])],
        fibre: pairs(a, "fibre"),
        tones,
    };
    let (long, side) = (args::u(a, "size", 4096).clamp(256, 8192) as usize, args::u(a, "tile", 1024).clamp(128, 4096) as usize);
    let (mut t, x) = (table(&w, long), cross(&w, side));
    if !a["color"].is_null() {
        crate::stock_wood::settle(&mut t, rgb(a, "color", [0.5; 3])?);
    }
    let c = mean(&t);
    st.texs.insert(format!("{id}.base"), Arc::new(t));
    st.texs.insert(format!("{id}.data"), Arc::new(x));
    let mut m = st.mat(&id);
    (m.base, m.base_tex, m.data_tex, m.normal_tex) = ([1.0; 4], Some(format!("{id}.base")), Some(format!("{id}.data")), None);
    m.recipe = Some(a.to_string());
    st.mats.insert(id.clone(), m);
    st.tiles.insert(id.clone(), [ACROSS; 2]);
    Ok(json!({"id": id, "mean": c, "across": ACROSS, "tile": TILE, "logs": w.logs, "rows": ROWS}))
}

fn wear(st: &mut Stage, a: &Value) -> Result<Value, ApiError> {
    let (id, from) = (args::s(a, "id", ""), args::s(a, "from", ""));
    let mut m = st.mat(from);
    for (k, v) in a["set"].as_object().into_iter().flatten() {
        m.set(k, &args::floats(&a["set"], k)).map_err(|e| args::bad("set", e, v))?;
    }
    for (k, _) in a["more"].as_object().into_iter().flatten() {
        m.params.insert(k.clone(), args::floats(&a["more"], k));
    }
    m.params.insert("stock.mean".into(), args::floats(a, "mean"));
    m.recipe = m.recipe.map(|r| format!("{r}{}{}", a["set"], a["more"]));
    st.mats.insert(id.to_string(), m);
    st.tiles.insert(id.to_string(), [ACROSS; 2]);
    Ok(json!({"id": id}))
}

pub fn register(reg: &mut Registry) {
    reg.command("stock.cast", "一批模板面:浇出来的混凝土,缝边、拉杆孔、气泡都在一张图里", |ctx, a| crate::stock_cast::sheet(stage(ctx), a)).open().inner();
    reg.command("stock.faces", "把许多块石头的面排进一张图,每块自己的料、自己的位置", |ctx, a| crate::stock_rock::faces(stage(ctx), a)).open().inner();
    reg.command("stock.trowel", "抹刀抹出来的面:一刀压一刀的弧痕、刀边棱、拖痕、慢起伏,四边接得上", |ctx, a| crate::stock_trowel::sheet(stage(ctx), a)).open().inner();
    reg.command("stock.bark", "树皮:一条条脊和会分叉的裂沟、翘起的薄片、苔,四边接得上", |ctx, a| crate::stock_bark::sheet(stage(ctx), a)).open().inner();
    reg.command("stock.form", "按模板的格子切开表面,每格指到图里的一块", |ctx, a| crate::stock_cast::form(stage(ctx), a)).open().inner();
    reg.command("stock.rain", "雨水从檐口、窗台、墙顶往下淌的痕迹,烘进第 2 套 UV", |ctx, a| crate::rain::run(stage(ctx), a)).open().inner();
    reg.command("stock.wear", "同一块料换一种做工:贴图共用", |ctx, a| wear(stage(ctx), a)).open().inner();
    reg.command("stock.wood", "一批原木:年轮表和横截面纤维图", |ctx, a| wood(stage(ctx), a)).open().inner();
    reg.command("stock.plan", "从料上切的件各要多大的贴图:[名字, 边长]", |ctx, a| crate::stock_bake::plan(stage(ctx), a)).open().inner();
    reg.command("stock.bake", "把从料上切的一件烘成普通贴图", |ctx, a| crate::stock_bake::bake(stage(ctx), a)).open().inner();
    reg.command("stock.slab", "从一块石料里切板:每个面按它在料里的位置烘,切口、厚边、折角都接得上", |ctx, a| crate::stock_slab::cut(stage(ctx), a)).open().inner();
    reg.command("stock.grain", "金属件的纹路往哪边走:绕轴、顺直线、顺路径;UV = (横着纹路, 顺着纹路),米", |ctx, a| crate::stock_metal::grain(stage(ctx), a)).open().inner();
    reg.command("stock.cut", "给零件记下它从料的哪一处切下来", |ctx, a| crate::stock_cut::cut(stage(ctx), a)).open().inner();
}
