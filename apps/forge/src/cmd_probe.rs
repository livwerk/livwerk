use crate::args;
use crate::cmd_form::{Form, build};
use crate::ray::Bvh;
use crate::sdf::{Op, Part};
use crate::stage::stage;
use crate::vox::Shape;
use engine_api::{Registry, Value, json};
use engine_core_mesh::v::*;

fn march(f: &Form, all: &Vec<u32>, o: V3, d: V3, far: f32) -> Option<(V3, V3)> {
    let g = |p: V3| f.at(all, p);
    let eps = (far * 1e-5).max(1e-6);
    let mut t = 0.0;
    let mut last = 0.0;
    let mut hit = None;
    for _ in 0..400 {
        let x = g(madd(o, d, t));
        if x < eps {
            hit = Some((last, t));
            break;
        }
        last = t;
        t += (x * 0.8).max(eps * 0.5);
        if t > far {
            return None;
        }
    }
    let (mut a, mut b) = hit?;
    if g(madd(o, d, a)) > 0.0 && g(madd(o, d, b)) < 0.0 {
        for _ in 0..24 {
            let m = (a + b) * 0.5;
            if g(madd(o, d, m)) > 0.0 { a = m } else { b = m }
        }
    }
    let p = madd(o, d, b);
    let e = (far * 2e-4).max(1e-5);
    let n = [0, 1, 2].map(|k| {
        let (mut a, mut b) = (p, p);
        (a[k], b[k]) = (p[k] - e, p[k] + e);
        g(b) - g(a)
    });
    Some((p, norm_or(n, mul(d, -1.0))))
}

fn rays(a: &Value) -> Vec<(V3, V3)> {
    a["rays"].as_array().into_iter().flatten().filter_map(|r| {
        let n = args::floats(&json!({"r": r}), "r");
        (n.len() == 6).then(|| ([n[0], n[1], n[2]], norm_or([n[3], n[4], n[5]], Y)))
    }).collect()
}

fn told(h: Option<(V3, V3)>) -> Value {
    h.map_or(Value::Null, |(p, n)| json!([p[0], p[1], p[2], n[0], n[1], n[2]]))
}

pub fn register(reg: &mut Registry) {
    reg.command("sculpt.probe", "从外面往零件上打射线,交回第一个碰到的表面点和法线(关系摆放用它找“头顶”“正面”在哪)。parts 同 sculpt.form;或者给 ids 打工作台上的物体", |ctx, a| {
        let st = stage(ctx);
        let list = rays(a);
        if a["ids"].is_null() {
            let mut mats = Vec::new();
            let parts: Vec<Part> = build(st, a, args::f(a, "blend", 0.0).max(0.0), &mut mats, "default")?;
            let (lo, hi) = parts.iter().filter(|p| p.op == Op::Add && p.reach.is_finite()).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, sub(p.at, [p.reach; 3])), vmax(h, add(p.at, [p.reach; 3]))));
            let f = Form(parts.into_iter().map(Part::seal).collect());
            let all = f.whole();
            let mid = mul(add(lo, hi), 0.5);
            let far = dist(lo, hi);
            let hits: Vec<Value> = list.iter().map(|(o, d)| told(march(&f, &all, *o, *d, dist(*o, mid) + far))).collect();
            return Ok(json!({"hits": hits, "bounds": [lo, hi]}));
        }
        let ids = st.pick(&args::strs(a, "ids"))?;
        let mut tris = Vec::new();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for id in &ids {
            let o = st.obj(id)?;
            let (l, h) = o.bounds();
            (lo, hi) = (vmin(lo, l), vmax(hi, h));
            if !list.is_empty() {
                for x in o.places() {
                    tris.extend((0..o.mesh.nt()).map(|t| o.mesh.tri_pos(t).map(|p| x.point(p))));
                }
            }
        }
        let (bvh, raw) = (Bvh::build(&tris), args::b(a, "raw", false));
        let hits: Vec<Value> = list.iter().map(|(o, d)| told(bvh.hit(*o, *d, 0.0, f32::INFINITY).map(|h| {
            let [a, b, c] = tris[h.tri as usize];
            let n = norm_or(cross(sub(b, a), sub(c, a)), Y);
            (madd(*o, *d, h.t), if !raw && dot(n, *d) > 0.0 { mul(n, -1.0) } else { n })
        }))).collect();
        Ok(json!({"hits": hits, "bounds": [lo, hi]}))
    })
    .opt("parts", "object[]", "无", "零件(同 sculpt.form)")
    .opt("ids", "string | string[]", "无", "工作台上的物体")
    .opt("blend", "number", "0", "没单独写 blend 的零件融多宽(米)")
    .opt("raw", "boolean", "false", "给 ids 时:法线照三角形本来的朝向,从里面打出来的不翻")
    .opt("rays", "[number, number, number, number, number, number][]", "无", "每条:[起点 x, y, z, 方向 x, y, z]")
    .ret("{hits: ([number, number, number, number, number, number] | null)[], bounds: [[number, number, number], [number, number, number]]}")
    .example(r#"{"parts": [{"kind": "ball", "r": 0.2}], "rays": [[0, 1, 0, 0, -1, 0]]}"#)
    .readonly()
    .inner();

    reg.command("stage.links", "记下哪些物体本来就该挨着、哪些本来就该悬空(挑毛病时不报)", |ctx, a| {
        let st = stage(ctx);
        for p in a["pairs"].as_array().into_iter().flatten() {
            if let (Some(x), Some(y)) = (p[0].as_str(), p[1].as_str()) {
                st.links.push((x.to_string(), y.to_string()));
            }
        }
        st.afloat.extend(args::strs(a, "float"));
        st.scans.extend(args::strs(a, "scans"));
        st.through.extend(args::strs(a, "through"));
        st.crews.extend(args::strs(a, "crews"));
        st.zones.extend(a["zones"].as_array().into_iter().flatten().map(crate::zone::read));
        Ok(json!({"links": st.links.len()}))
    })
    .opt("pairs", "[string, string][]", "无", "挨着的两个零件(名字同 stage.names)")
    .opt("float", "string[]", "无", "悬空是故意的零件")
    .opt("scans", "string[]", "无", "外面来的扫描模型:不查网格毛病")
    .opt("through", "string[]", "无", "穿过别的零件是故意的零件")
    .opt("crews", "string[]", "无", "assemble 装出来的:里面的件互相也查穿模")
    .opt("zones", "object[]", "无", "要空出来的地方(楼梯两头、踏步头顶)")
    .ret("{links: number}")
    .example(r#"{"pairs": [["帽", "头"]]}"#)
    .inner();

    reg.command("stage.names", "记下每份网格是脚本里的哪个零件(问位置、挑毛病时按这个名字说)", |ctx, a| {
        let st = stage(ctx);
        for p in a["list"].as_array().into_iter().flatten() {
            if let (Some(x), Some(y)) = (p[0].as_str(), p[1].as_str()) {
                st.names.insert(x.to_string(), y.to_string());
            }
        }
        Ok(json!({"names": st.names.len()}))
    })
    .arg("list", "[string, string][]", "[网格的地址, 零件的名字]")
    .ret("{names: number}")
    .example(r#"{"list": [["lamp||0#0", "灯"]]}"#)
    .inner();
}
