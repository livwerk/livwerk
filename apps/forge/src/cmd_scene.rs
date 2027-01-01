use crate::args;
use crate::stage::{Obj, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::{Mesh, V3};
use std::sync::Arc;

const TOP: V3 = [0.20, 0.30, 0.52];
const RIM: V3 = [0.42, 0.45, 0.51];
const LOW: V3 = [0.17, 0.15, 0.12];
const BACK: [V3; 2] = [[0.18, 0.33, 0.60], [0.70, 0.76, 0.82]];

fn rgb_of(v: &Value) -> Result<V3, ApiError> {
    args::color(&json!({"back": v}), "back", [0.0; 4]).map(|c| [c[0], c[1], c[2]])
}

pub fn register(reg: &mut Registry) {
    reg.command("film.sky", "布天光:太阳(方位、高度、颜色、强度)、天光(上、一圈、下三处的颜色和强度)、背景渐变一起换。不写的用缺省(晴天下午)。之后还能用 light.set / light.env / render.set 微调;先调它再 film.render", |_, a| {
        let rgb = |k: &str, d: V3| args::color(a, k, [d[0], d[1], d[2], 1.0]).map(|c| [c[0], c[1], c[2]]);
        let (top, rim, low) = (rgb("sky", TOP)?, rgb("horizon", RIM)?, rgb("ground", LOW)?);
        let back = match a["back"].as_array() {
            None => [(top, TOP, BACK[0]), (rim, RIM, BACK[1])].map(|(c, d, b)| std::array::from_fn(|i| c[i] / d[i] * b[i])),
            Some(l) if l.len() == 2 => [rgb_of(&l[0])?, rgb_of(&l[1])?],
            Some(_) => return Err(args::bad("back", "must be [top color, bottom color]", &a["back"])),
        };
        let k = args::f(a, "ambient", 1.0).max(0.0);
        let sun = json!({"yaw": args::f(a, "yaw", 40.0), "pitch": args::f(a, "pitch", 30.0), "color": rgb("color", [1.0, 0.91, 0.78])?, "intensity": args::f(a, "intensity", 2.2).max(0.0), "size": args::f(a, "size", 0.8)});
        let back: [V3; 2] = back.map(|c: V3| c.map(|x| x * k));
        let [top, rim, low] = [top, rim, low].map(|c| c.map(|x| x * k));
        Ok(json!({"sun": sun, "then": [["light.set", sun], ["light.env", {"sky": top, "horizon": rim, "ground": low}], ["render.set", {"background": back}], ["light.envmap", {"off": true}]]}))
    })
    .opt("yaw", "number", "40", "太阳的水平角(度):0 = 从 +z 来,正 = 偏向 +x;侧着照立体感最强")
    .opt("pitch", "number", "30", "太阳多高(度):正午 50 以上,日落前 10 左右")
    .opt("color", "[number, number, number] | string", "[1, 0.91, 0.78]", "太阳的颜色:线性 RGB 或 \"#rrggbb\"")
    .opt("intensity", "number", "2.2", "太阳多强;0 = 没有太阳,月光 0.1 左右")
    .opt("size", "number", "0.8", "太阳看上去多大(度):越大影子边越软,阴天 35")
    .opt("sky", "[number, number, number] | string", "[0.2, 0.3, 0.52]", "天光:正上方的颜色")
    .opt("horizon", "[number, number, number] | string", "[0.42, 0.45, 0.51]", "天光:水平一圈的颜色")
    .opt("ground", "[number, number, number] | string", "[0.17, 0.15, 0.12]", "天光:从地面往上反的颜色")
    .opt("ambient", "number", "1", "天光多强:上面三处的颜色和背景一起乘几倍")
    .opt("back", "[[number, number, number] | string, [number, number, number] | string]", "跟着 sky 和 horizon 变", "背景渐变:[上, 下] 两处的颜色")
    .ret("{sun: object}")
    .example(r##"{"pitch": 11, "color": [1, 0.62, 0.32], "intensity": 3, "horizon": [0.72, 0.48, 0.32]}"##);

    crate::cmd_mesh::placed(reg.command("mesh.sign", "招牌 / 画 / 屏幕:一块按图片宽高比定尺寸的板,正面(朝 +z)贴图,glow 大于 0 就自己发光(霓虹、灯箱、大屏);侧面和背面是边框材质。原点在板的中心。同一张招牌挂很多处用 mesh.place", |ctx, a| {
        let id = args::s(a, "id", "").to_string();
        let path = args::s(a, "image", "").to_string();
        let st = stage(ctx);
        let tex = if st.texs.contains_key(&path) { path } else {
            let p = args::path(a, "image")?;
            let bytes = std::fs::read(&p).map_err(|e| crate::cmd_io::io_err("read image", &p, e))?;
            let im = crate::imgfile::decode(&bytes, &p).map_err(|e| ApiError::new("bad_file", e).with("path", p.display().to_string()))?;
            let t = crate::imgfile::shrink(crate::stage::Tex { w: im.w, h: im.h, px: im.px, srgb: true }, args::u(a, "max", 1024));
            let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("sign").to_string();
            st.texs.entry(name.clone()).or_insert_with(|| Arc::new(t));
            name
        };
        let t = st.tex(&tex)?;
        let ratio = t.w as f32 / t.h.max(1) as f32;
        let (w, h) = match (a["w"].as_f64(), a["h"].as_f64()) { (Some(w), Some(h)) => (w as f32, h as f32), (Some(w), None) => (w as f32, w as f32 / ratio), (None, Some(h)) => (h as f32 * ratio, h as f32), _ => (ratio, 1.0) };
        if w <= 0.0 || h <= 0.0 {
            return Err(args::bad("w", "and h must be positive (meters)", &a["w"]));
        }
        let glow = args::f(a, "glow", 0.0).max(0.0);
        let face = format!("{tex}.sign{}", if glow > 0.0 { format!(".{glow}") } else { String::new() });
        let mut mt = st.mat(&face);
        mt.base = if glow > 0.0 { [0.35, 0.35, 0.35, 1.0] } else { [1.0; 4] };
        mt.base_tex = Some(tex.clone());
        mt.put("surf.rough", args::f(a, "rough", 0.45));
        if glow > 0.0 {
            mt.emit_tex = Some(tex);
            let _ = mt.set("surf.emit_rgb", &[glow; 3]);
        }
        st.mats.insert(face.clone(), mt);
        let d = args::f(a, "depth", 0.08).max(0.0005);
        let side = args::s(a, "mat", "sign_frame").to_string();
        if !st.mats.contains_key(&side) {
            let mut m = st.mat(&side);
            m.base = [0.05, 0.05, 0.055, 1.0];
            st.mats.insert(side.clone(), m);
        }
        let mut m = engine_core_mesh::prims::boxy(&side, [w, h, d], 0.0, 1);
        let k = m.mat(&face);
        for t in 0..m.nt() {
            let v = m.tri(t);
            if v.iter().all(|i| m.nrm[*i][2] > 0.9) {
                m.tri_mat[t] = k;
                v.iter().for_each(|i| m.uv[*i] = [0.5 - m.pos[*i][0] / w, 0.5 - m.pos[*i][1] / h]);
            }
        }
        let xf = args::place(a)?;
        let ob = st.objs.entry(id.clone()).or_insert_with(|| Obj::new(Mesh::new()));
        ob.mesh.append(&m, xf);
        let mut out = crate::cmd_mesh::brief(&id, &ob.mesh);
        out["w"] = json!(w);
        out["h"] = json!(h);
        out["mat"] = json!(face);
        Ok(out)
    })
    .arg("id", "string", "物体名(已有就接进去)")
    .arg("image", "string", "图片文件,或 tex.load 读进来的贴图名")
    .opt("w", "number", "按图的宽高比", "宽(米)")
    .opt("h", "number", "w 也没给时 1", "高(米)")
    .opt("depth", "number", "0.08", "板多厚(米)")
    .opt("glow", "number", "0", "发光多亮(1 = 和图一样亮,夜景 3 … 8)")
    .opt("rough", "number", "0.45", "正面的粗糙度")
    .opt("max", "number", "1024", "图的最长边封到多少像素(招牌多时调小,GLB 才不大)"))
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], w: number, h: number, mat: string}")
    .example(r#"{"id": "cola", "image": "art/cola.png", "w": 6, "glow": 4, "at": [0, 12, 4.1]}"#);
}

pub fn follow(v: &mut Value) -> Vec<(String, Value)> {
    let Some(Value::Array(l)) = v.as_object_mut().and_then(|o| o.remove("then")) else { return Vec::new() };
    l.into_iter().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].clone()))).collect()
}
