pub struct DataPacker {
    rough: [u8; 256],
    metal: [u8; 256],
    ao: [u8; 256],
    r0: u8,
    a0: u8,
}

fn to8(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl DataPacker {
    pub fn new(rough: f32, metal: f32, strength: f32) -> DataPacker {
        DataPacker {
            rough: std::array::from_fn(|v| to8(v as f32 / 255.0 * rough)),
            metal: std::array::from_fn(|v| to8(v as f32 / 255.0 * metal)),
            ao: std::array::from_fn(|v| to8(1.0 + strength * (v as f32 / 255.0 - 1.0))),
            r0: to8(rough),
            a0: to8(metal),
        }
    }

    pub fn texel(&self, mr: Option<[u8; 4]>, ao: Option<u8>, coat: Option<u8>) -> [u8; 4] {
        let (r, a) = mr.map_or((self.r0, self.a0), |m| (self.rough[m[1] as usize], self.metal[m[2] as usize]));
        [r, coat.unwrap_or(128), ao.map_or(255, |o| self.ao[o as usize]), a]
    }
}

pub fn to_mr(data: [u8; 4]) -> [u8; 4] {
    [data[2], data[0], data[3], 255]
}
