use crate::args;
use crate::glb_scene::Splat;
use crate::q;
use crate::stage::stage;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use std::sync::Arc;

const SHAPES: [&str; 6] = ["box", "sphere", "capsule", "cylinder", "hull", "mesh"];
const KINDS: [&str; 3] = ["dynamic", "static", "trigger"];

pub fn register(reg: &mut Registry) {
    reg.command("phys.set", "给物体标上刚体,存 GLB 时写成 KHR_physics_rigid_bodies:引擎用 object.load 载进去自己就会掉、会撞(别的认这个扩展的引擎也行)。这里只是标,工作台上不动;要在 livwerk 里算一段动画用 sim 那一组", |ctx, a| {
        let st = stage(ctx);
        let id = args::s(a, "id", "").to_string();
        st.obj(&id)?;
        if args::b(a, "off", false) {
            st.phys.remove(&id);
            return Ok(json!({"id": id, "on": false}));
        }
        let (shape, kind) = (args::s(a, "shape", "hull"), args::s(a, "kind", "dynamic"));
        if !SHAPES.contains(&shape) {
            return Err(args::bad("shape", "must be box, sphere, capsule, cylinder, hull or mesh", &a["shape"]));
        }
        if !KINDS.contains(&kind) {
            return Err(args::bad("kind", "must be dynamic, static or trigger", &a["kind"]));
        }
        let mut v = json!({"shape": shape, "kind": kind, "friction": args::f(a, "friction", 0.6).max(0.0), "bounce": args::f(a, "bounce", 0.0).clamp(0.0, 1.0)});
        if !a["mass"].is_null() {
            v["mass"] = json!(args::pos(a, "mass", 1.0)?);
        }
        st.phys.insert(id.clone(), v);
        Ok(json!({"id": id, "on": true}))
    })
    .arg("id", "string", "物体")
    .opt("shape", "string", "\"hull\"", "碰撞的形状:box / sphere / capsule / cylinder(按包围盒定大小)、hull(凸包)、mesh(原网格,给不动的场景用)")
    .opt("kind", "string", "\"dynamic\"", "dynamic = 会动;static = 只挡别人;trigger = 触发区(不挡,进出发事件)")
    .opt("mass", "number", "按体积(每立方米 1000 千克)", "质量,千克")
    .opt("friction", "number", "0.6", "摩擦")
    .opt("bounce", "number", "0", "弹性,0 … 1")
    .opt("off", "boolean", "false", "去掉")
    .ret("{id: string, on: boolean}")
    .example(r#"{"id": "crate", "shape": "box", "mass": 12}"#);

    reg.command("splat.load", "读一份三维高斯(3DGS 训练出来的 .ply)当点云 id;存 GLB 时写成标准的 KHR_gaussian_splatting,引擎用 object.load 载进去就画。工作台的预览图、离线出图里不画它", |ctx, a| {
        let path = args::path(a, "path")?;
        let bytes = std::fs::read(&path).map_err(|e| ApiError::new("io", format!("Cannot read {}: {e}", path.display())))?;
        let cloud = crate::splat_ply::read(&bytes).map_err(|e| ApiError::new("bad_file", e).with("path", path.display().to_string()))?;
        let turn = match args::s(a, "up", "-y") {
            "-y" => q::axis_angle(X, 180.0),
            "z" => q::axis_angle(X, -90.0),
            "y" => q::QID,
            _ => return Err(args::bad("up", "must be -y, y or z", &a["up"])),
        };
        let at = args::v3(a, "at", [0.0; 3])?;
        let k = args::pos(a, "scale", 1.0)?;
        let xf = q::compose([-at[0], at[1], at[2]], q::mul(q::axis_angle(Y, -args::f(a, "yaw", 0.0)), turn), [k; 3]);
        let (n, degree) = (cloud.pos.len(), match cloud.sh.len() { 16.. => 3, 9.. => 2, 4.. => 1, _ => 0 });
        let id = args::s(a, "id", "").to_string();
        stage(ctx).clouds.insert(id.clone(), Splat { cloud: Arc::new(cloud), xf });
        Ok(json!({"id": id, "count": n, "degree": degree}))
    })
    .arg("path", "string", "3DGS 的 .ply(小端二进制,带 f_dc、scale、rot、opacity)")
    .arg("id", "string", "叫什么")
    .opt("up", "string", "\"-y\"", "文件里哪边朝上:-y(COLMAP 出来的,最常见)、y、z")
    .opt("at", "[number, number, number]", "[0, 0, 0]", "摆在哪,米")
    .opt("yaw", "number", "0", "绕竖轴转几度")
    .opt("scale", "number", "1", "整体放大几倍(训练出来的尺寸不是米)")
    .ret("{id: string, count: number, degree: number}")
    .example(r#"{"path": "scan/point_cloud.ply", "id": "street"}"#);

    reg.command("splat.drop", "扔掉一份三维高斯", |ctx, a| {
        let id = args::s(a, "id", "");
        let st = stage(ctx);
        match st.clouds.remove(id) {
            Some(_) => Ok(Value::Null),
            None => Err(ApiError::not_found(format!("No splat named {id}")).with("have", st.clouds.keys().cloned().collect::<Vec<_>>())),
        }
    })
    .arg("id", "string", "哪一份")
    .ret("null")
    .example(r#"{"id": "street"}"#);
}
