use crate::args;
use crate::cmd_mesh::brief;
use crate::stage::stage;
use engine_api::{ApiError, Ctx, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, Xf};

pub struct Ball {
    pub at: Option<V3>,
    pub drop: f32,
    pub fit: f32,
    pub mix: f32,
}

pub fn ball(m: &mut Mesh, tris: Option<&[bool]>, b: &Ball) -> Option<(usize, V3, V3)> {
    let mut on = vec![tris.is_none(); m.nv()];
    if let Some(t) = tris {
        for k in (0..m.nt()).filter(|k| t[*k]) {
            m.tri(k).into_iter().for_each(|v| on[v] = true);
        }
    }
    let (mut lo, mut hi, mut n) = ([f32::MAX; 3], [f32::MIN; 3], 0usize);
    for (p, _) in m.pos.iter().zip(&on).filter(|(_, o)| **o) {
        (lo, hi, n) = (vmin(lo, *p), vmax(hi, *p), n + 1);
    }
    if n == 0 {
        return None;
    }
    let half = mul(sub(hi, lo), 0.5).map(|h| h.max(1e-4));
    let c = b.at.unwrap_or_else(|| {
        let c = mul(add(lo, hi), 0.5);
        [c[0], c[1] - b.drop * half[1], c[2]]
    });
    let w = half.map(|h| h.powf(-b.fit));
    for i in (0..m.nv()).filter(|i| on[*i]) {
        let d = sub(m.pos[i], c);
        let out = norm_or([d[0] * w[0], d[1] * w[1], d[2] * w[2]], m.nrm[i]);
        m.nrm[i] = norm_or(lerp(m.nrm[i], out, b.mix), out);
    }
    Some((n, c, half))
}

pub fn cmd(ctx: &mut Ctx, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "");
    let st = stage(ctx);
    let sel = crate::sel::need(st, id, a)?;
    let ob = st.obj_mut(id)?;
    let o = &a["ball"];
    if !(o.is_object() || o.as_bool() == Some(true)) {
        return Err(args::bad("ball", "must be true or {at?, drop?, fit?, mix?}", o));
    }
    let num = |k: &str, d: f32, lo: f32, hi: f32| match o[k].as_f64().map(|x| x as f32) {
        None if o[k].is_null() => Ok(d),
        Some(x) if x >= lo && x <= hi => Ok(x),
        _ => Err(args::bad("ball", format!("{k} must be a number from {lo} to {hi}"), o)),
    };
    let at = if o["at"].is_null() { None } else { Some(ob.xf.inverse().unwrap_or(Xf::ID).point(args::v3(o, "at", [0.0; 3])?)) };
    let b = Ball { at, drop: num("drop", 0.0, -8.0, 8.0)?, fit: num("fit", 1.0, 0.0, 2.0)?, mix: num("mix", 1.0, 0.0, 1.0)? };
    let done = ball(&mut ob.mesh, sel.as_ref().map(|s| s.tris.as_slice()), &b);
    let (n, c, half) = done.ok_or_else(|| ApiError::new("bad_args", format!("Object {id} has no vertices")))?;
    let mut out = brief(id, &ob.mesh);
    out["ball"] = json!({"verts": n, "center": ob.xf.point(c), "half": half});
    if let Some(s) = &sel {
        out["selected"] = json!(s.count());
    }
    Ok(out)
}

fn pivot(ctx: &mut Ctx, a: &Value) -> Result<Value, ApiError> {
    let id = args::s(a, "id", "");
    let ob = stage(ctx).obj_mut(id)?;
    if ob.rig.is_some() || ob.follow.is_some() {
        return Err(args::bad("id", "is skinned or follows a bone, so its origin cannot move", &a["id"]));
    }
    ob.mesh.transform(ob.xf);
    let (lo, hi) = ob.mesh.bounds();
    let at = args::v3(a, "at", [(lo[0] + hi[0]) * 0.5, lo[1], (lo[2] + hi[2]) * 0.5])?;
    ob.mesh.transform(Xf::translate(mul(at, -1.0)));
    ob.xf = Xf::translate(at);
    let mut out = brief(id, &ob.mesh);
    out["pivot"] = json!(at);
    Ok(out)
}

pub fn register(reg: &mut Registry) {
    reg.command("mesh.pivot", "挪物体的原点(东西在世界里不动):顶点改成相对 at 的,摆放补回来;存 GLB 时这个物体的节点就在 at。引擎里按\"离自己原点多高\"算的效果(材质参数 sway.* 的整株随风摆)要原点在根上。之后再用世界坐标改它的命令照常", pivot)
        .arg("id", "string", "物体")
        .opt("at", "[number, number, number]", "包围盒底面的中心", "新原点(世界坐标,米)")
        .ret("{id: string, verts: number, tris: number, size: [number, number, number], pivot: [number, number, number]}")
        .example(r#"{"id": "tree"}"#);
}
