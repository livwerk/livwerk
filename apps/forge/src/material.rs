use std::collections::BTreeMap;
use std::sync::OnceLock;
use engine_api::Value;

pub const KINDS: &[(&str, &str, &str)] = &[
    ("generic", "", "通用(没指定种类的材质)"),
    ("skin", "", "皮肤"),
    ("face", "skin", "脸(皮肤 + 脸的明暗控制)"),
    ("eye", "", "眼睛"),
    ("mouth", "", "口腔、牙、舌"),
    ("hair", "", "头发"),
    ("cloth", "", "衣料"),
    ("sky", "generic", "天空、远景、场景里的光效(风格可以给它单独的入口)"),
    ("stage", "generic", "场景的地形(风格可以给它单独的入口)"),
    ("vista", "generic", "云海、水面、巨物这类大面积的远景(风格可以给它单独的入口)"),
    ("craft", "generic", "建筑和器物(风格可以给它单独的入口)"),
    ("part1", "generic", "风格自己分的第 1 组(给单独的入口,着色器拆小、编得快)"),
    ("part2", "generic", "风格自己分的第 2 组(给单独的入口,着色器拆小、编得快)"),
    ("part3", "generic", "风格自己分的第 3 组(给单独的入口,着色器拆小、编得快)"),
    ("part4", "generic", "风格自己分的第 4 组(给单独的入口,着色器拆小、编得快)"),
    ("part5", "generic", "风格自己分的第 5 组(给单独的入口,着色器拆小、编得快)"),
    ("part6", "generic", "风格自己分的第 6 组(给单独的入口,着色器拆小、编得快)"),
    ("part7", "generic", "风格自己分的第 7 组(给单独的入口,着色器拆小、编得快)"),
    ("part8", "generic", "风格自己分的第 8 组(给单独的入口,着色器拆小、编得快)"),
    ("part9", "generic", "风格自己分的第 9 组(给单独的入口,着色器拆小、编得快)"),
    ("part10", "generic", "风格自己分的第 10 组(给单独的入口,着色器拆小、编得快)"),
    ("part11", "generic", "风格自己分的第 11 组(给单独的入口,着色器拆小、编得快)"),
    ("part12", "generic", "风格自己分的第 12 组(给单独的入口,着色器拆小、编得快)"),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Num, Color }

pub struct Param { pub kind: Kind, pub min: f32, pub max: f32, default: Vec<f32> }
pub struct Def(BTreeMap<String, Param>);
pub struct Style {
    pub def: Def,
    pub shared: Def,
    pub spec: Value,
    presets: BTreeMap<String, MaterialParams>,
}
pub type MaterialParams = BTreeMap<String, Vec<f32>>;

impl Def {
    fn new(value: &Value) -> Self {
        let raw: BTreeMap<String, (f32, f32, Vec<f32>)> = serde_json::from_value(value.clone()).unwrap();
        Def(raw.into_iter().map(|(key,(min,max,default))| {
            let kind = if default.len() == 3 { Kind::Color } else { Kind::Num };
            (key, Param { kind, min, max, default })
        }).collect())
    }
    pub fn find(&self, name: &str) -> Option<&Param> { self.0.get(name) }
}

pub fn style() -> &'static Style {
    static DATA: OnceLock<Style> = OnceLock::new();
    DATA.get_or_init(|| {
        let spec: Value = serde_json::from_str(include_str!("materials.json")).unwrap();
        let presets = serde_json::from_value(spec["presets"].clone()).unwrap();
        Style { def: Def::new(&spec["pars"]), shared: Def::new(&spec["shared"]), spec, presets }
    })
}

pub fn resolve(kind: &str, sheer: bool, asset: &[(String,Vec<f32>)], own: &[(String,Vec<f32>)]) -> MaterialParams {
    let st = style();
    let mut result = MaterialParams::new();
    if sheer { result.insert("blend.mode".into(), vec![1.0]); }
    let parent = KINDS.iter().find(|row| row.0 == kind).map_or("", |row| row.1);
    let mut set = |key: &String, value: &Vec<f32>| {
        if let Some(p) = st.def.find(key) && value.len() == p.default.len() && value.iter().all(|x| x.is_finite()) {
            result.insert(key.clone(), value.iter().map(|x| x.clamp(p.min, p.max)).collect());
        }
    };
    for (k,v) in asset { set(k,v); }
    for group in ["all",parent,kind] {
        if let Some(values) = st.presets.get(group) { for (k,v) in values { set(k,v); } }
    }
    for (k,v) in own { set(k,v); }
    result
}

pub fn get(p: &MaterialParams, name: &str) -> Option<Vec<f32>> {
    p.get(name).cloned().or_else(|| style().def.find(name).map(|x| x.default.clone()))
}
