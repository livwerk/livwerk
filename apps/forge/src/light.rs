use engine_api::{ApiError, Ctx, Value, json, num32, vec32, Registry};
use engine_core_mesh::v::V3;
use std::collections::BTreeMap;
const DEFAULT_LIGHT_SIZE: f32 = 15.0;
pub const DEFAULT_ENV: [V3;3] = [[0.9,0.9,0.92],[0.55,0.55,0.56],[0.3,0.29,0.28]];
pub const DEFAULT_LIGHT: [f32; 2] = [39.3, 48.4];
const NEW_LAMP: Lamp = Lamp { yaw: 180.0, pitch: 20.0, color: [1.0; 3], intensity: 0.5, size: DEFAULT_LIGHT_SIZE };
const ROUND: [f32; 3] = [1.0, 0.0, 0.0];
const KEY: &str = "";
const SHAPE_KEYS: [(&str, f32, f32); 3] = [("aspect", 0.1, 10.0), ("box", 0.0, 1.0), ("focus", 0.0, 1.0)];
const KEY_LAMP: Lamp = Lamp { yaw: DEFAULT_LIGHT[0], pitch: DEFAULT_LIGHT[1], color: [1.0; 3], intensity: 1.0, size: DEFAULT_LIGHT_SIZE };
const RIGS: &[(&str, &str, &[(&str, f32, f32, f32, f32)])] = &[("studio", "写实棚拍:相机两侧各一个大柔光箱(主灯偏右上、辅灯偏左),头顶偏后再压一盏;环境回到缺省的中性摄影棚", &[("", 32.0, 30.0, 0.6, 17.0), ("fill", -38.0, 22.0, 0.45, 17.0), ("top", 170.0, 62.0, 0.35, 17.0)]), ("studio_front", "写实棚拍、主灯正前:主灯在相机正前上方(体侧暗下去、形体从中间往两边转暗),左前低处一盏很弱的补灯,顶灯同 studio;柔光箱大一号。对着三视参考图调出来的", &[("", 0.0, 35.0, 0.78, 22.0), ("fill", -25.0, 10.0, 0.18, 22.0), ("top", 170.0, 62.0, 0.42, 22.0)])];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub yaw: f32,
    pub pitch: f32,
    pub color: [f32; 3],
    pub intensity: f32,
    pub size: f32,
}

impl Lamp {
    pub fn dir(&self) -> V3 {
        let (y,p)=(self.yaw.to_radians(),self.pitch.to_radians());
        [y.sin()*p.cos(),p.sin(),y.cos()*p.cos()]
    }
    fn json(&self, shape: [f32; 3]) -> Value {
        json!({ "yaw": num32(self.yaw), "pitch": num32(self.pitch), "color": vec32(&self.color), "intensity": num32(self.intensity), "size": num32(self.size), "aspect": num32(shape[0]), "box": num32(shape[1]), "focus": num32(shape[2]) })
    }


}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lights {
    pub key: Option<Lamp>,
    pub more: BTreeMap<String, Lamp>,
    pub sky: [f32; 3],
    pub ground: [f32; 3],
    pub env: Option<[[f32; 3]; 3]>,
    pub shape: BTreeMap<String, [f32; 3]>,
    pub local: BTreeMap<String, crate::light_local::Local>,
}

impl Lights {
    pub fn shape_of(&self, name: &str) -> [f32; 3] {
        self.shape.get(name).copied().unwrap_or(ROUND)
    }
}


fn color(v: &Value, what: &str) -> Result<Option<[f32; 3]>, ApiError> {
    if v.is_null() {
        return Ok(None);
    }
    let c: Vec<f32> = v.as_array().into_iter().flatten().filter_map(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0).map(|x| x as f32).collect();
    match (v.as_array().map(Vec::len), c.len()) {
        (Some(3), 3) => Ok(Some([c[0], c[1], c[2]])),
        _ => Err(ApiError::bad_args(format!("{what} must be three numbers [r, g, b], 0 or more (linear color)")).with("given", v.clone())),
    }
}

fn lamp(v: &Value, base: (Lamp, [f32; 3]), what: &str) -> Result<(Lamp, [f32; 3]), ApiError> {
    let f = |k: &str, d: f32| v[k].as_f64().filter(|x| x.is_finite()).map_or(d, |x| x as f32);
    let (base, was) = base;
    let shape = std::array::from_fn(|k| f(SHAPE_KEYS[k].0, was[k]).clamp(SHAPE_KEYS[k].1, SHAPE_KEYS[k].2));
    Ok((Lamp { yaw: f("yaw", base.yaw), pitch: f("pitch", base.pitch).clamp(-89.0, 89.0), color: color(&v["color"], what)?.unwrap_or(base.color), intensity: f("intensity", base.intensity).max(0.0), size: f("size", base.size).clamp(0.0, 60.0) }, shape))
}

impl Lights {
    fn set_shape(&mut self, name: &str, shape: [f32; 3]) {
        if shape == ROUND {
            self.shape.remove(name);
        } else {
            self.shape.insert(name.to_string(), shape);
        }
    }
}

pub(crate) fn cmd_set(ctx: &mut Ctx, args: &Value) -> Result<Value, ApiError> {
    let most = 4096;
    let l = ctx.get_mut::<Lights>();
    let Some(name) = args["name"].as_str().filter(|n| *n != "key") else {
        let (now, shape) = lamp(args, (l.key.unwrap_or(KEY_LAMP), l.shape_of(KEY)), "color")?;
        l.key = Some(now);
        l.set_shape(KEY, shape);
        return Ok(now.json(shape));
    };
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(ApiError::bad_args("Light names use only letters, digits, _ and -").with("given", name));
    }
    if args["remove"].as_bool() == Some(true) {
        (l.shape.remove(name), l.local.remove(name));
        return Ok(json!({ "name": name, "removed": l.more.remove(name).is_some() }));
    }
    let local = crate::light_local::read(args, l.local.get(name).copied())?;
    let others = l.more.keys().filter(|n| *n != name);
    crate::light_local::room(others.clone().filter(|n| !l.local.contains_key(*n)).count(), others.count(), local.is_some(), most)?;
    let (now, shape) = lamp(args, (l.more.get(name).copied().unwrap_or(NEW_LAMP), l.shape_of(name)), "color")?;
    l.more.insert(name.to_string(), now);
    l.set_shape(name, shape);
    let mut out = now.json(shape);
    out["name"] = json!(name);
    match local {
        Some(x) => drop((l.local.insert(name.to_string(), x), x.put(&mut out))),
        None => drop(l.local.remove(name)),
    }
    Ok(out)
}

fn cmd_ambient(ctx: &mut Ctx, args: &Value) -> Result<Value, ApiError> {
    let (sky, ground) = (color(&args["sky"], "sky")?, color(&args["ground"], "ground")?);
    let l = ctx.get_mut::<Lights>();
    (l.sky, l.ground) = (sky.unwrap_or(l.sky), ground.unwrap_or(l.ground));
    Ok(json!({ "sky": vec32(&l.sky), "ground": vec32(&l.ground) }))
}

fn env_json(e: &[[f32; 3]; 3]) -> Value {
    json!({ "sky": vec32(&e[0]), "horizon": vec32(&e[1]), "ground": vec32(&e[2]) })
}

fn cmd_env(ctx: &mut Ctx, args: &Value) -> Result<Value, ApiError> {
    let given = [color(&args["sky"], "sky")?, color(&args["horizon"], "horizon")?, color(&args["ground"], "ground")?];
    let l = ctx.get_mut::<Lights>();
    if args["reset"].as_bool() == Some(true) {
        l.env = None;
    }
    if given.iter().any(Option::is_some) {
        let was = l.env.unwrap_or(DEFAULT_ENV);
        l.env = Some(std::array::from_fn(|k| given[k].unwrap_or(was[k])));
    }
    Ok(env_json(&l.env.unwrap_or(DEFAULT_ENV)))
}

fn cmd_rig(ctx: &mut Ctx, args: &Value) -> Result<Value, ApiError> {
    let name = args["name"].as_str().unwrap_or("");
    let Some(rig) = RIGS.iter().find(|r| r.0 == name) else {
        let have: Vec<Value> = RIGS.iter().map(|r| json!({ "name": r.0, "doc": r.1 })).collect();
        return Err(ApiError::not_found(format!("No lighting named {name}")).with("rigs", have));
    };
    let yaw = args["yaw"].as_f64().filter(|x| x.is_finite()).map_or_else(|| ctx.get::<crate::runtime::View>().yaw, |x| x as f32);
    let l = ctx.get_mut::<Lights>();
    (l.key, l.env) = (None, None);
    (l.more.clear(), l.shape.clear(), l.local.clear());
    for (lamp, turn, pitch, intensity, size) in rig.2 {
        let x = Lamp { yaw: yaw + turn, pitch: *pitch, color: [1.0; 3], intensity: *intensity, size: *size };
        if lamp.is_empty() {
            l.key = Some(x);
        } else {
            l.more.insert(lamp.to_string(), x);
        }
    }
    cmd_list(ctx, &Value::Null)
}

fn cmd_list(ctx: &mut Ctx, _: &Value) -> Result<Value, ApiError> {
    let l = ctx.get::<Lights>();
    let with_local = |n: &String, mut v: Value| -> Value {
        l.local.get(n).into_iter().for_each(|x| x.put(&mut v));
        v
    };
    let more: serde_json::Map<String, Value> = l.more.iter().map(|(n, m)| (n.clone(), with_local(n, m.json(l.shape_of(n))))).collect();
    Ok(json!({ "key": l.key.map(|k| k.json(l.shape_of(KEY))), "more": more, "ambient": { "sky": vec32(&l.sky), "ground": vec32(&l.ground) }, "env": env_json(&l.env.unwrap_or(DEFAULT_ENV)) }))
}

pub fn register(reg: &mut Registry) {
    reg.init(|ctx| {
        ctx.insert(Lights::default());
    });
    reg.command("light.set", "设一盏灯(只改给了的项)。不给 name = 主光;给了 name = 另一盏,没有就新加。方向光至多 3 盏;带 position 的局部灯至多 43 盏,离人最近的 3 盏有影子", cmd_set)
        .opt("name", "string", "主光", "灯的名字(字母、数字、_、-);key 也是主光")
        .opt("yaw", "number", "不改", "水平角,度;0 = 从角色正前方来,正 = 偏向 +X")
        .opt("pitch", "number", "不改", "俯仰角,度;正 = 从上方来")
        .opt("color", "[number, number, number]", "不改", "颜色,线性 RGB")
        .opt("intensity", "number", "不改", "强度(主光缺省 1)")
        .opt("size", "number", "不改", "大小:角半径,度(从被照的点看过去灯的半高张多大的角;0 = 一个点 … 60;缺省 15)。高光成片不成片、阴影的边软不软跟它走")
        .opt("aspect", "number", "不改", "宽 ÷ 高(0.1 … 10;缺省 1):横向的角半径 = size × aspect")
        .opt("box", "number", "不改", "样子:0 = 圆的(椭圆),1 = 方的(圆角矩形);缺省 0。眼睛里、油亮的皮肤上照出来的亮斑是这个形状")
        .opt("focus", "number", "不改", "亮度在灯面上怎么分布:0 = 匀的(照出来是平顶、边清楚的一块),1 = 中间最亮、往边上渐暗(一团亮芯带一圈晕);缺省 0")
        .opt("position", "[number, number, number] | false", "不改", "灯在哪,米(只对有名字的):给了它这盏灯就是局部灯(屋里的台灯、顶灯、环形灯)—— 亮度随距离衰减(intensity = 离灯 1 米处的亮度,\
             和方向光的强度同一把尺;距离平方反比),有自己的一张阴影图(角色和静态场景块都挡它的光)。yaw / pitch / size 这时不看。false = 变回方向光")
        .opt("target", "[number, number, number] | false", "不改", "局部灯照向哪一点(聚光的轴;点光只查朝着它的 100° 里的影子);没给过 / false = 朝着角色那边")
        .opt("range", "number", "不改", "局部灯的射程,米(0.3 … 100;缺省 6):到这么远亮度收到 0")
        .opt("radius", "number", "不改", "局部灯本身的半径,米(0.001 … 2;缺省 0.05):高光多大、影子的半影多宽跟着它(灯罩 0.1 上下,环形灯 0.2)")
        .opt("cone", "number", "不改", "聚光的半张角,度(0 … 75;缺省 0 = 点光,往哪边都照):只照轴周围这么大的一圈,边上渐暗")
        .opt("soft", "number", "不改", "聚光的柔边(0 … 1;缺省 0 = 只有最外一成渐暗):1 = 从正中一路暗到边,像真的射灯")
        .opt("shadow", "boolean", "不改", "局部灯投不投影(缺省 true)。false = 这盏灯不投影:不占离人近的那几个带阴影图的名额(人走动时名额不会换到它身上、画面不跳),\
             并进多灯(light.rtshadow 按格子挑灯)时也不打阴影光线 —— 灯罩里的灯、只管把屋里照亮的补光用它")
        .opt("remove", "boolean", "false", "去掉这盏灯(只对有名字的)")
        .example("{\"name\": \"lamp\", \"position\": [-1.2, 0.95, -1.7], \"color\": [1, 0.66, 0.36], \"intensity\": 0.6, \"radius\": 0.12, \"range\": 5}")
        .ret("{yaw: number, pitch: number, color: number[], intensity: number, size: number, aspect: number, box: number, focus: number, name?: string, position?: number[], target?: number[], range?: number, radius?: number, cone?: number, soft?: number, shadow?: false} | {name: string, removed: boolean}");
    reg.command("light.rig", "摆一套定好的布光(换掉现在所有的灯,环境回到缺省;环境光 light.ambient 不动)。整套跟着 yaw 转,不给 yaw = 相机现在的水平角(先摆相机再调它)。现有:studio = 写实棚拍的三盏柔光箱(主灯右前上、辅灯左前、顶灯头顶偏后);studio_front = 主灯正前上、补灯很弱(体侧暗、形体更立体)。摆完就是普通的灯,照样能用 light.set 再改", cmd_rig)
        .arg("name", "string", "哪一套:studio | studio_front")
        .opt("yaw", "number", "相机的水平角", "整套对着哪个水平角摆,度(一般 = 相机的 yaw)")
        .example("{\"name\": \"studio\"}")
        .ret("{key: object | null, more: Record<string, object>, ambient: object, env: object}");
    reg.command("light.ambient", "设环境光(只改给了的项):从上方来的颜色和从下方来的颜色,着色器按法线朝上多少在两者之间过渡", cmd_ambient)
        .opt("sky", "[number, number, number]", "不改", "从上方来的颜色,线性 RGB")
        .opt("ground", "[number, number, number]", "不改", "从下方来的颜色,线性 RGB")
        .example("{\"sky\": [0.1, 0.12, 0.16], \"ground\": [0.08, 0.06, 0.05]}")
        .ret("{sky: number[], ground: number[]}");
    reg.command("light.env", "设环境(只改给了的项):正上方、水平一圈、正下方三个颜色,按仰角平滑过渡;标准受光的风格(接口第 2 版)拿它出漫射和反射。没设过 = 一间中性的摄影棚。第 1 版的风格不看它(它们只认 light.ambient)", cmd_env)
        .opt("sky", "[number, number, number]", "不改", "正上方的颜色,线性 RGB(可以大于 1)")
        .opt("horizon", "[number, number, number]", "不改", "水平一圈的颜色")
        .opt("ground", "[number, number, number]", "不改", "正下方的颜色")
        .opt("reset", "boolean", "false", "先回到缺省的摄影棚,再套给了的项")
        .example("{\"sky\": [1.2, 1.2, 1.25], \"horizon\": [0.6, 0.6, 0.6]}")
        .ret("{sky: number[], horizon: number[], ground: number[]}");
    reg.command("light.list", "列出现在的灯:主光(没设过 = null)、别的灯、环境光", cmd_list)
        .no_args()
        .readonly()
        .example("{}")
        .ret("{key: {yaw: number, pitch: number, color: number[], intensity: number} | null, more: Record<string, {yaw: number, pitch: number, color: number[], intensity: number}>, ambient: {sky: number[], ground: number[]}, env: {sky: number[], horizon: number[], ground: number[]}}");
}
