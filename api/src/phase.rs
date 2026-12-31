#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Phase {
    Input,
    Flow,
    Animate,
    PoseFix,
    PhysLayer,
    PoseDrive,
    Jiggle,
    Contact,
    Prepare,
    Camera,
    Upload,
    Render,
    End,
}

impl Phase {
    pub const ALL: [Phase; 13] = [Phase::Input, Phase::Flow, Phase::Animate, Phase::PoseFix, Phase::PhysLayer, Phase::PoseDrive, Phase::Jiggle, Phase::Contact, Phase::Prepare, Phase::Camera, Phase::Upload, Phase::Render, Phase::End];
    pub fn from_name(name: &str) -> Option<Phase> {
        Phase::ALL.into_iter().find(|p| p.name() == name)
    }
    pub fn name(self) -> &'static str {
        ["Input", "Flow", "Animate", "PoseFix", "PhysLayer", "PoseDrive", "Jiggle", "Contact", "Prepare", "Camera", "Upload", "Render", "End"][self as usize]
    }
}
