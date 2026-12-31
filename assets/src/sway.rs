pub struct SwayChain {
    pub root: String,
    pub head: bool,
    pub radius: f32,
    pub single: bool,
}

pub struct SwayCollider {
    pub name: String,
    pub bone: String,
    pub radius: f32,
    pub height: f32,
    pub direction: char,
    pub center: [f32; 3],
}

pub struct Sway {
    pub chains: Vec<SwayChain>,
    pub colliders: Vec<SwayCollider>,
    pub links: Vec<(String, String)>,
    pub head_links: Vec<(String, String)>,
}
