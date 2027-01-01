use crate::{args, light, material};
use engine_api::{ApiError, Ctx, Plugin, Registry, Value, json};
use engine_core_mesh::v::*;
use engine_core_trace::{Backdrop, Camera, Display, Fog, Lamp, Setup, Sky, env::Env};
use std::sync::Arc;

pub struct Runtime;

#[derive(Clone)]
pub struct View {
    pub yaw: f32,
    target: V3,
    up: V3,
    cam: Camera,
    fog: Fog,
    back: [V3;2],
    display: Display,
    map: Option<Arc<Env>>,
    background: Option<f32>,
    rows: Vec<[f32;13]>,
}

impl Default for View {
    fn default() -> Self {
        let target = [0.0, 0.9, 0.0];
        let (y,p)=(rad(20.0),rad(8.0));
        let eye=add(target,mul([y.sin()*p.cos(),p.sin(),y.cos()*p.cos()],3.2));
        Self { yaw: 20.0, target, up:Y, cam: Camera::look(eye,target,Y,30.0),
            fog: Fog::default(), back: [[0.11,0.13,0.19],[0.17,0.18,0.21]], display: Display::default(),
            map: None, background: None, rows: Vec::new() }
    }
}

pub fn setup(ctx: &Ctx) -> Setup {
    let v = ctx.get::<View>();
    let lights = ctx.get::<light::Lights>();
    let sun = lights.key.unwrap_or(light::Lamp {yaw:39.3,pitch:48.4,color:[1.0;3],intensity:1.0,size:15.0});
    let mut lamps = Vec::new();
    for (name, lamp) in std::iter::once(("", &sun)).chain(lights.more.iter().map(|(n,k)|(n.as_str(),k))) {
        let rgb = mul(lamp.color, lamp.intensity);
        let [aspect,boxy,focus] = lights.shape_of(name);
        lamps.push(if let Some(local) = lights.local.get(name) {
            Lamp::Local { pos:local.position, rgb, range:local.range, radius:local.radius, cone:local.cone.to_radians(),
                axis:norm_or(sub(local.target.unwrap_or(v.target),local.position),mul(Y,-1.0)),shadow:local.shadow }
        } else { Lamp::Dir { to:lamp.dir(), rgb, size:lamp.size.to_radians(), aspect, boxy, focus } });
    }
    for r in &v.rows {
        lamps.push(Lamp::Local { pos:[r[0],r[1],r[2]],rgb:mul([r[3],r[4],r[5]],r[6]),range:r[7],radius:r[8],
            cone:r[9].rem_euclid(100.0).to_radians(),axis:norm_or([r[10],r[11],r[12]],mul(Y,-1.0)),shadow:true });
    }
    let sky = Sky { env:lights.env.unwrap_or(light::DEFAULT_ENV),map:v.map.clone() };
    let backdrop = if v.background.is_some() && v.map.is_some() { Backdrop::Env } else { Backdrop::Gradient(v.back[0],v.back[1]) };
    let mut cam=v.cam;
    if cam.focus<=0.0 { cam.focus=dist(v.cam.pos,v.target); }
    Setup { cam, lamps, sky, backdrop, fog:v.fog.clone(), display:v.display, time:0.0, open:0.0 }
}

pub fn names(ctx: &Ctx) -> Vec<String> {
    let (lights, rows) = (ctx.get::<light::Lights>(), &ctx.get::<View>().rows);
    std::iter::once("sun".to_string()).chain(lights.more.keys().cloned()).chain((1..=rows.len()).map(|k| format!("lamp {k}"))).collect()
}

pub fn written(ctx: &Ctx) -> (Option<[f32;6]>,Vec<[f32;13]>) {
    let sun = ctx.get::<light::Lights>().key.map(|k| [k.yaw,k.pitch,k.color[0],k.color[1],k.color[2],k.intensity]);
    (sun, ctx.get::<View>().rows.clone())
}

pub fn take(ctx: &mut Ctx, sun: Option<[f32;6]>, rows: Vec<[f32;13]>) -> Result<(),ApiError> {
    if ctx.get::<View>().rows.len()+rows.len()>65536 { return Err(ApiError::bad_args("Too many lamps")); }
    if let Some(s) = sun { light::cmd_set(ctx,&json!({"yaw":s[0],"pitch":s[1],"color":[s[2],s[3],s[4]],"intensity":s[5]}))?; }
    ctx.get_mut::<View>().rows.extend(rows);
    Ok(())
}

type ResultJson = Result<Value,ApiError>;

fn camera(ctx: &mut Ctx, a:&Value) -> ResultJson {
    let v = ctx.get_mut::<View>();
    let old = &v.cam;
    let mut eye = args::v3(a,"position",old.pos)?;
    let turn = !a["heading"].is_null() || !a["tilt"].is_null();
    let fixed = !a["target"].is_null();
    if [fixed, !a["forward"].is_null(),turn].iter().filter(|x| **x).count()>1 || fixed && !a["distance"].is_null() {
        return Err(ApiError::bad_args("Choose target, forward or heading/tilt; target implies distance"));
    }
    let aim = args::v3(a,"target",v.target)?;
    let forward = if fixed { sub(aim,eye) } else if turn {
        let h = rad(args::f(a,"heading",v.yaw-180.0));
        let t = rad(args::f(a,"tilt",old.fwd[1].clamp(-1.0,1.0).asin().to_degrees()));
        [h.sin()*t.cos(),t.sin(),h.cos()*t.cos()]
    } else { args::v3(a,"forward",old.fwd)? };
    let up = args::v3(a,"up",v.up)?;
    if len(forward)<1e-6 || len(up)<1e-6 { return Err(ApiError::bad_args("Expected nonzero camera direction and up vector")); }
    let dir = norm(forward);
    let yaw = (-dir[0]).atan2(-dir[2]);
    let pitch = (-dir[1]).clamp(-1.0,1.0).asin().clamp(rad(-89.5),rad(89.5));
    let distance = if fixed { len(forward) } else { args::f(a,"distance",dist(old.pos,v.target)) }.clamp(0.05,10000.0);
    let offset = mul([yaw.sin()*pitch.cos(),pitch.sin(),yaw.cos()*pitch.cos()],distance);
    let target = if fixed { eye=add(aim,offset); aim } else { sub(eye,offset) };
    let fov = args::f(a,"fov",(2.0*old.tan_half.atan()).to_degrees()).clamp(5.0,120.0);
    let mut cam = Camera::look(eye,target,up,fov);
    cam.aperture = old.aperture;
    cam.focus = old.focus;
    cam.shift = if a["shift"].is_null() {old.shift} else {serde_json::from_value(a["shift"].clone()).map_err(|_|ApiError::bad_args("shift requires [x,y]"))?};
    if cam.shift.iter().any(|s| !s.is_finite() || s.abs()>4.0) { return Err(ApiError::bad_args("shift outside [-4,4]")); }
    v.yaw=yaw.to_degrees();
    v.up=up;
    v.target=target;
    v.cam=cam;
    Ok(json!({"eye":eye,"target":target,"forward":v.cam.fwd,"fov":fov,"yaw":v.yaw,"pitch":pitch.to_degrees(),"distance":distance,"up":up,"shift":v.cam.shift,"follow":null}))
}

fn render(ctx: &mut Ctx,a:&Value) -> ResultJson {
    let v = ctx.get_mut::<View>();
    if a.get("background")==Some(&Value::Null) { v.back=View::default().back; } else if !a["background"].is_null() {
        v.back = match serde_json::from_value::<V3>(a["background"].clone()) {
            Ok(rgb)=>[rgb;2], _=>serde_json::from_value(a["background"].clone()).map_err(|_|ApiError::bad_args("Expected RGB or [top,bottom]"))?
        };
    }
    v.cam.aperture = args::f(a,"dof",v.cam.aperture*1000.0).clamp(0.0,200.0)*0.001;
    v.cam.focus = args::f(a,"focus",v.cam.focus).clamp(0.0,10000.0);
    v.display.auto = args::f(a,"exposure",v.display.auto).clamp(0.0,10.0);
    Ok(json!({"background":v.back,"dof":v.cam.aperture*1000.0,"focus":v.cam.focus,"exposure":v.display.auto}))
}

fn fog(ctx: &mut Ctx,a:&Value) -> ResultJson {
    let mut f = ctx.get::<View>().fog.clone();
    f.color=args::v3(a,"color",f.color)?;
    f.sun=args::v3(a,"sun",f.sun)?;
    f.density=args::f(a,"density",f.density).max(0.0);
    f.start=args::f(a,"start",f.start).max(0.0);
    f.low=args::f(a,"low",f.low).max(0.0);
    f.height=args::f(a,"height",f.height);
    f.falloff=args::f(a,"falloff",f.falloff).max(0.0);
    f.aniso=args::f(a,"aniso",f.aniso).clamp(-0.99,0.99);
    f.patch=args::f(a,"patch",f.patch).max(0.0);
    f.patch_size=args::f(a,"patch_size",f.patch_size).max(0.001);
    let result=json!({"density":f.density,"start":f.start,"color":f.color,"low":f.low,"height":f.height,"falloff":f.falloff,"sun":f.sun,"aniso":f.aniso,"patch":f.patch,"patch_size":f.patch_size});
    ctx.get_mut::<View>().fog=f;
    Ok(result)
}

fn envmap(ctx:&mut Ctx,a:&Value) -> ResultJson {
    let v=ctx.get_mut::<View>();
    if args::b(a,"off",false) { v.map=None; v.background=None; return Ok(Value::Null); }
    let power=args::f(a,"gain",v.map.as_ref().map_or(1.0,|e|e.power));
    let rotate=args::f(a,"rotate",v.map.as_ref().map_or(0.0,|e|e.rotate));
    if !(0.0..=64.0).contains(&power) || rotate.abs()>3600.0 { return Err(ApiError::bad_args("Environment gain or rotation out of range")); }
    let background=match a.get("background") {
        None=>v.background,
        Some(Value::Null|Value::Bool(false))=>None,
        Some(x)=>Some(x.as_f64().filter(|n| (0.0..=1.0).contains(n)).ok_or_else(||ApiError::bad_args("background requires false or a value in [0,1]"))? as f32),
    };
    if !a["path"].is_null() {
        let path=args::path(a,"path")?;
        let bytes=std::fs::read(&path).map_err(|e|ApiError::bad_args(e.to_string()))?;
        let hdr=engine_assets::hdr::parse_hdr(&bytes).map_err(ApiError::bad_args)?;
        v.map=Some(Arc::new(Env::new(&path.to_string_lossy(),hdr.width,hdr.height,hdr.rgb,power,rotate)));
    } else if let Some(e)=&v.map && (power!=e.power || rotate!=e.rotate) {
        v.map=Some(Arc::new(Env::new(&e.path,e.w,e.h,e.px.clone(),power,rotate)));
    }
    let e=v.map.as_ref().ok_or_else(||ApiError::bad_args("Provide an HDR path first"))?;
    v.background=background;
    Ok(json!({"source":{"path":e.path},"size":[e.w,e.h],"gain":power,"rotate":rotate,"background":background}))
}

fn style(ctx:&mut Ctx,a:&Value) -> ResultJson {
    if args::s(a,"name","std3d")!="std3d" { return Err(ApiError::bad_args("Only std3d is supported")); }
    let v=ctx.get_mut::<View>();
    let mut d=if args::b(a,"reset",false) { Display::default() } else { v.display };
    d.auto=v.display.auto;
    if !a["set"].is_null() {
        for (key,value) in a["set"].as_object().ok_or_else(||ApiError::bad_args("Expected parameters"))? {
            let p=material::style().shared.find(key).ok_or_else(||ApiError::bad_args(key.clone()))?;
            let x=(value.as_f64().ok_or_else(||ApiError::bad_args(key.clone()))? as f32).clamp(p.min,p.max);
            match key.as_str() {
                "glow"=>d.glow=x,
                "glow_mm"=>d.glow_mm=x,
                "glow_at"=>d.glow_at=x,
                "light"=>d.light=x,
                "exposure"=>d.exposure=x,
                "contrast"=>d.contrast=x,
                "shoulder"=>d.shoulder=x,
                "white"=>d.white=x,
                "saturation"=>d.saturation=x,
                "agx"=>d.agx=x>0.5,
                "temp"=>d.temp=x,
                "tint"=>d.tint=x,
                "lift"=>d.lift=x,
                "vignette"=>d.vignette=x,
                "grain"=>d.grain=x,
                _=>return Err(ApiError::bad_args(format!("Unsupported shared parameter {key}"))),
            }
        }
    }
    v.display=d;
    Ok(json!({"name":"std3d","shared":{"glow":{"value":d.glow},"glow_mm":{"value":d.glow_mm},"glow_at":{"value":d.glow_at},"light":{"value":d.light},"exposure":{"value":d.exposure},"contrast":{"value":d.contrast},"shoulder":{"value":d.shoulder},"white":{"value":d.white},"saturation":{"value":d.saturation},"agx":{"value":d.agx},"temp":{"value":d.temp},"tint":{"value":d.tint},"lift":{"value":d.lift},"vignette":{"value":d.vignette},"grain":{"value":d.grain}}}))
}

impl Plugin for Runtime {
    fn name(&self) -> &'static str { "core" }
    fn register(&self,reg:&mut Registry,_:&mut Ctx) {
        reg.init(|ctx| { ctx.insert(View::default()); });
        light::register(reg);
        reg.command("camera.look","Set the camera",camera)
            .opt("position","number[]","current","Eye").opt("target","number[]","current","Look at")
            .opt("forward","number[]","current","Direction").opt("up","number[]","Y","Up vector")
            .opt("heading","number","current","Degrees").opt("tilt","number","current","Degrees")
            .opt("distance","number","current","Distance").opt("fov","number","30","Degrees").opt("shift","number[]","current","Lens shift");
        reg.command("render.set","Set the background and lens",render)
            .opt("background","number[] | number[][]","current","RGB or gradient").opt("dof","number","0","Aperture in mm")
            .opt("focus","number","auto","Focal distance").opt("exposure","number","current","Auto exposure");
        reg.command("light.envmap","Radiance HDR environment",envmap)
            .opt("path","string","current","HDR path").opt("gain","number","1","Power")
            .opt("rotate","number","0","Rotation").opt("background","number | false","false","Visible sky").opt("off","boolean","false","Remove environment");
        let cmd=reg.command("fog.set","Set atmospheric fog",fog);
        for k in ["density","start","low","height","falloff","aniso","patch","patch_size"] { cmd.opt(k,"number","current",k); }
        for k in ["color","sun"] { cmd.opt(k,"number[]","current",k); }
        reg.command("style.set","Set display parameters",style).opt("name","string","std3d","Style").opt("set","Record<string, number>","current","Display settings").opt("reset","boolean","false","Reset display");
        reg.command("look.params","List material parameters",|_,a| {
            if args::s(a,"style","std3d")!="std3d" { return Err(ApiError::bad_args("Only std3d is supported")); }
            let kinds: Vec<_>=material::KINDS.iter().map(|(kind,parent,doc)|json!({"kind":kind,"parent":parent,"doc":doc})).collect();
            let params: Vec<_>=material::style().spec["pars"].as_object().unwrap().iter().map(|(name,p)|json!({"name":name,"min":p[0],"max":p[1],"default":if p[2].as_array().unwrap().len()==1 {&p[2][0]} else {&p[2]}})).collect();
            Ok(json!({"style":"std3d","kinds":kinds,"params":params,"styles":["std3d"],"default_style":"std3d","presets":["default"]}))
        }).opt("style","string","std3d","Style").readonly();
    }
}
