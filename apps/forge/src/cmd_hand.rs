use crate::args;
use crate::hand::{Grip, Opts, Thumb, build};
use crate::sm::Sm;
use crate::stage::{Obj, stage};
use engine_api::{Registry, Value, json};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

const OPEN: [f32; 3] = [2.0, 5.0, 4.0];
const FIST: [f32; 3] = [84.0, 98.0, 62.0];

fn pose(name: &str) -> Option<([[f32; 3]; 4], f32, Thumb)> {
    Some(match name {
        "open" => ([OPEN; 4], 6.0, Thumb::Open),
        "flat" => ([[0.0, 0.0, 0.0]; 4], 1.0, Thumb::Along),
        "relaxed" => ([[16.0, 24.0, 12.0], [22.0, 29.0, 15.0], [28.0, 33.0, 17.0], [32.0, 34.0, 18.0]], 3.0, Thumb::Relaxed),
        "fist" => ([FIST; 4], 0.5, Thumb::Over),
        "point" => ([[4.0, 6.0, 4.0], FIST, FIST, FIST], 1.0, Thumb::Over),
        "hold" => ([[62.0, 34.0, 14.0], [64.0, 36.0, 15.0], [66.0, 35.0, 15.0], [68.0, 32.0, 14.0]], 2.5, Thumb::Relaxed),
        "grip" => ([[45.0, 50.0, 30.0]; 4], 1.0, Thumb::Over),
        _ => return None,
    })
}

pub fn register(reg: &mut Registry) {
    reg.command("sculpt.hand", "按骨线长出一只手(连手腕,可以连着小臂):四指长短粗细各不相同、指节处有转折和横纹、指背平指腹鼓、有指甲、指根的蹼、手背的筋和掌骨、拇指和掌根的肉。姿势用名字,或给每根手指的弯曲角度;给 grip(一根棍子的轴线和半径)就自动弯到正好握住它,拇指压在食指上", |ctx, a| {
        let id = args::s(a, "id", "").to_string();
        if id.is_empty() {
            return Err(args::bad("id", "must not be empty", &a["id"]));
        }
        let len = args::pos(a, "length", 0.19)?;
        let g = &a["grip"];
        let name = args::s(a, "pose", if g.is_object() { "grip" } else { "relaxed" });
        let (mut curl, spread, mut thumb) = pose(name).ok_or_else(|| args::bad("pose", "must be open, flat, relaxed, fist, point, hold or grip", &a["pose"]))?;
        match &a["curl"] {
            Value::Number(n) => { let t = n.as_f64().unwrap_or(0.0) as f32; curl = [[0, 1, 2].map(|k| OPEN[k] + (FIST[k] - OPEN[k]) * t); 4] }
            Value::Array(l) => for (i, x) in l.iter().take(4).enumerate() {
                let v = args::floats(&json!({"v": x}), "v");
                match v.len() { 1 => curl[i] = [0, 1, 2].map(|k| OPEN[k] + (FIST[k] - OPEN[k]) * v[0]), 3 => curl[i] = [v[0], v[1], v[2]], _ => return Err(args::bad("curl", "needs one number per finger (0 straight … 1 clenched) or three angles [base, middle, tip]", x)) }
            },
            _ => {}
        }
        if let Some(t) = a["thumb"].as_str() {
            thumb = match t { "open" => Thumb::Open, "relaxed" => Thumb::Relaxed, "over" => Thumb::Over, "along" => Thumb::Along, "clamp" => Thumb::Clamp, _ => return Err(args::bad("thumb", "must be open, relaxed, over, along or clamp", &a["thumb"])) };
        }
        let y = norm_or(args::v3(a, "dir", Y)?, Y);
        let z = args::v3(a, "palm", Z)?;
        let z = norm_or(sub(z, mul(y, dot(z, y))), perp(y));
        let x = if args::s(a, "side", "right") == "left" { cross(y, z) } else { cross(z, y) };
        let thick = args::f(a, "thick", 1.0).clamp(0.5, 2.0);
        let grip = if g.is_object() { Some(Grip { at: args::v3(g, "at", [0.0; 3])?, dir: norm_or(args::v3(g, "dir", Y)?, Y), r: args::pos(g, "r", len * 0.09)? }) } else { None };
        let t = match (&grip, a["at"].is_null()) {
            (Some(g), true) => {
                let c = sub(g.at, mul(z, g.r + 0.050 * len * thick));
                sub(c, mul(y, 0.352 * len))
            }
            _ => args::v3(a, "at", [0.0; 3])?,
        };
        let touch = match a["touch"].as_str() {
            Some(k) => {
                let m = stage(ctx).obj(k)?.whole();
                Some(crate::ray::Bvh::build(&(0..m.nt()).map(|t| m.tri_pos(t)).collect::<Vec<_>>()))
            }
            None => None,
        };
        let arm = if a["arm"].is_object() {
            let p = args::v3s(&a["arm"], "path", 1)?;
            let mut r = args::floats(&a["arm"], "r");
            if r.is_empty() { r = vec![len * 0.14] }
            let r = crate::cmd_form::spread(&r, p.len().max(1));
            Some((p, r))
        } else { None };
        let o = Opts { w: Xf { x: mul(x, len), y: mul(y, len), z: mul(z, len), t }, len, curl, spread: args::f(a, "spread", spread), thumb, grip, touch, thick, arm, age: args::f(a, "wrinkles", 1.0).max(0.0), seed: args::u(a, "seed", 1) };
        let made = build(&o);
        let mat = args::s(a, "mat", "default").to_string();
        let h = if a["size"].is_number() { args::pos(a, "size", len / 130.0)? } else { len / 130.0 };
        let mesh = crate::cmd_form::sweep_mesh(made.parts, vec![mat], h, 3, 70.0)?;
        let mut m = Sm::new(&mesh, Xf::ID);
        if o.age > 0.0 {
            let soup: Vec<[V3; 3]> = m.tris.iter().map(|t| t.map(|v| m.pos[v as usize])).collect();
            let bvh = crate::ray::Bvh::build(&soup);
            let (lo, hi) = mesh.bounds();
            crate::stroke::together(&mut m, &made.strokes, &crate::way::Hint { bvh: &bvh, diag: dist(lo, hi) }, 2_000_000, 1);
        }
        let st = stage(ctx);
        let ob = st.objs.entry(id.clone()).or_insert_with(|| Obj::new(Mesh::new()));
        (ob.mesh, ob.xf) = (m.mesh(70.0), Xf::ID);
        let mut out = crate::cmd_mesh::brief(&id, &ob.mesh);
        out["wrist"] = json!(t);
        out["knuckles"] = json!(made.fingers.iter().map(|f| o.w.point(f.j[0])).collect::<Vec<_>>());
        out["tips"] = json!(made.fingers.iter().map(|f| o.w.point(f.j[3])).collect::<Vec<_>>());
        out["solid"] = crate::cmd_mesh::solid(&ob.mesh);
        Ok(out)
    })
    .arg("id", "string", "物体名(已有的换掉)")
    .opt("side", "\"right\" | \"left\"", "right", "右手还是左手")
    .opt("length", "number", "0.19", "手长(米):手腕到中指尖;真人约 0.18")
    .opt("at", "[number, number, number]", "[0, 0, 0];给了 grip 就自动", "手腕在哪")
    .opt("dir", "[number, number, number]", "[0, 1, 0]", "手掌往哪伸(手腕 → 指根的方向;握棍子时斜着跨过棍子最自然,和棍子成 50° … 90°)")
    .opt("palm", "[number, number, number]", "[0, 0, 1]", "掌心朝哪(握棍子时朝着棍子)")
    .opt("pose", "string", "\"relaxed\",有 grip 时 \"grip\"", "open 张开、flat 并拢伸直、relaxed 自然垂着、fist 拳、point 食指指着、hold 托着 / 扣着书板盘子、grip 握棍子")
    .opt("grip", "{at?: [number, number, number], dir?: [number, number, number], r?: number}", "无", "握着的棍子:轴线上一点(掌心贴着的那一点)、方向、半径;每根手指自动弯到刚好贴着它")
    .opt("touch", "string", "无", "按着 / 扣着哪个物体(书、盘子、栏杆、肩膀):每根手指从伸直弯到刚好碰到它的表面")
    .opt("curl", "number | (number | [number, number, number])[]", "按 pose", "自己定弯曲:一个数(0 伸直 … 1 握紧),或四根手指(食、中、无名、小)各给一个数 / 三个角度 [指根, 中节, 末节](度)")
    .opt("thumb", "string", "按 pose", "拇指:open 张开、relaxed 自然、over 压在食指上、along 贴着食指侧面、clamp 立起来和四指对着夹(夹书、夹板子:四指在前,拇指在后)")
    .opt("spread", "number", "按 pose", "手指之间张开几度")
    .opt("thick", "number", "1", "粗壮的程度(0.85 纤细、1.15 粗壮)")
    .opt("arm", "{path: [number, number, number][], r?: number | number[]}", "无(到手腕为止)", "连着的小臂:从手腕往肘走的几个点和各处的半径(米);和手腕融成一体")
    .opt("wrinkles", "number", "1", "指节横纹、掌纹多深(0 = 没有)")
    .opt("size", "number", "手长的 1/130", "格子边长(米)")
    .opt("mat", "string", "\"default\"", "材质")
    .opt("seed", "number", "1", "各指弯曲的细小差别")
    .ret("{id: string, verts: number, tris: number, size: [number, number, number], wrist: [number, number, number], knuckles: [number, number, number][], tips: [number, number, number][], solid: {closed: boolean, volume: number | null}}")
    .example(r#"{"id": "hand", "side": "right", "length": 0.19, "dir": [0.6, 0.5, 0.6], "palm": [-0.8, 0, 0.6], "grip": {"at": [0, 1.4, 0.2], "dir": [0, 1, 0], "r": 0.02}, "arm": {"path": [[0.02, 1.15, 0.05]], "r": 0.04}}"#);
}
