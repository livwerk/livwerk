use crate::Ctx;

pub type DeformCpuFn = fn(&Ctx, &str, usize, &mut [[f32; 3]], &mut [[f32; 3]]);

#[derive(Clone, Copy)]
pub struct DeformStageInfo {
    pub name: &'static str,
    pub order: i32,
    pub cpu: Option<DeformCpuFn>,
}

#[derive(Clone, Default)]
pub struct DeformChainInfo {
    pub stages: Vec<DeformStageInfo>,
}

impl DeformChainInfo {
    pub fn gpu_only(&self) -> Vec<&'static str> {
        self.stages.iter().filter(|s| s.cpu.is_none()).map(|s| s.name).collect()
    }
}
