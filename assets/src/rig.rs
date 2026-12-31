pub struct RigTwist {
    pub bend: String,
    pub twist: String,
    pub axis: [f32; 3],
    pub tip: Option<String>,
}

pub struct RigMimic {
    pub bone: String,
    pub source: String,
    pub ratio: f32,
}

pub struct RigEyes {
    pub look: [String; 2],
    pub head: [String; 2],
    pub blink: String,
}

pub struct RigIk {
    pub handle: String,
    pub target: String,
    pub loops: u32,
    pub unit: f32,
    pub links: Vec<RigIkLink>,
}

pub struct RigIkLink {
    pub bone: String,
    pub limit: Option<([f32; 3], [f32; 3])>,
}

pub struct Rig {
    pub twists: Vec<RigTwist>,
    pub mimics: Vec<RigMimic>,
    pub eyes: Option<RigEyes>,
    pub legs: Vec<[String; 3]>,
    pub toes: Vec<String>,
    pub iks: Vec<RigIk>,
}
