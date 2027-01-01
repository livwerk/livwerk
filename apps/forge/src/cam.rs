use engine_api::ApiError;
use engine_core_base::fm;
use engine_core_mesh::v::*;

#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub pos: V3,
    pub fwd: V3,
    pub right: V3,
    pub up: V3,
    pub tan_half: f32,
    pub ortho: Option<f32>,
}

impl Cam {
    pub fn look(pos: V3, target: V3, up_hint: V3, fov_deg: f32) -> Cam {
        let fwd = norm_or(sub(target, pos), Z);
        let mut right = cross(up_hint, fwd);
        if len(right) < 1e-6 {
            right = cross(Z, fwd);
        }
        if len(right) < 1e-6 {
            right = X;
        }
        let right = norm(right);
        Cam { pos, fwd, right, up: cross(fwd, right), tan_half: fm::tanf(rad(fov_deg * 0.5)), ortho: None }
    }

    pub fn ray(&self, sx: f32, sy: f32, aspect: f32) -> (V3, V3) {
        match self.ortho {
            Some(h) => (add(self.pos, add(mul(self.right, sx * h * aspect), mul(self.up, sy * h))), self.fwd),
            None => (self.pos, norm(add(self.fwd, add(mul(self.right, sx * self.tan_half * aspect), mul(self.up, sy * self.tan_half))))),
        }
    }
}

pub const VIEWS: &str = "front (the object faces +Z), back, left, right, top, bottom, iso (front right, above), iso2 (back left, above), az<azimuth>el<elevation> such as az30el20 (azimuth 0 = front, positive turns toward +X)";

pub fn named(view: &str, lo: V3, hi: V3, aspect: f32) -> Result<Cam, ApiError> {
    let c = mul(add(lo, hi), 0.5);
    let r = fm::maxf(len(sub(hi, lo)) * 0.5, 1e-4);
    let (dir, up, ortho) = match view {
        "front" => (Z, Y, true),
        "back" => ([0.0, 0.0, -1.0], Y, true),
        "right" => (X, Y, true),
        "left" => ([-1.0, 0.0, 0.0], Y, true),
        "top" => (Y, [0.0, 0.0, -1.0], true),
        "bottom" => ([0.0, -1.0, 0.0], Z, true),
        "iso" => (norm([0.65, 0.5, 1.0]), Y, false),
        "iso2" => (norm([-0.65, 0.5, -1.0]), Y, false),
        v => {
            let parsed = v.strip_prefix("az").and_then(|x| x.split_once("el")).and_then(|(a, e)| Some((a.parse::<f32>().ok()?, e.parse::<f32>().ok()?)));
            let Some((az, el)) = parsed else {
                return Err(ApiError::bad_args(format!("Unknown view {v}")).with("view", v).hint(format!("Available: {VIEWS}")));
            };
            let (sa, ca, se, ce) = (fm::sinf(rad(az)), fm::cosf(rad(az)), fm::sinf(rad(el)), fm::cosf(rad(el)));
            ([sa * ce, se, ca * ce], Y, false)
        }
    };
    if ortho {
        let mut cam = Cam::look(madd(c, dir, r * 4.0), c, up, 30.0);
        let mut half = 1e-4f32;
        for k in 0..8 {
            let p = [if k & 1 == 0 { lo[0] } else { hi[0] }, if k & 2 == 0 { lo[1] } else { hi[1] }, if k & 4 == 0 { lo[2] } else { hi[2] }];
            let d = sub(p, c);
            half = fm::maxf(half, fm::maxf(fm::absf(dot(d, cam.up)), fm::absf(dot(d, cam.right)) / aspect));
        }
        cam.ortho = Some(half * 1.06);
        Ok(cam)
    } else {
        let fov = 35.0f32;
        let fit = fm::minf(1.0, aspect);
        let dist = r / (fm::sinf(rad(fov * 0.5)) * fit) * 1.04;
        Ok(Cam::look(madd(c, dir, dist), c, up, fov))
    }
}
