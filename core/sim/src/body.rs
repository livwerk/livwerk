use engine_core_mesh::v::*;

#[derive(Clone, Debug)]
pub struct Body {
    pub pose: Xf,
    pub was: Xf,
    pub mid: V3,
    pub v: V3,
    pub w: V3,
    pub start: (V3, V3),
    pub light: f32,
    pub held: bool,
    pub load: (V3, V3),
    pub turn: [V3; 3],
}

impl Body {
    pub fn middle(&self, pose: &Xf) -> V3 {
        pose.point(self.mid)
    }

    fn bend(&self, v: V3) -> V3 {
        [dot(self.turn[0], v), dot(self.turn[1], v), dot(self.turn[2], v)]
    }

    pub fn give(&self, at: V3, n: V3) -> f32 {
        if self.held {
            return 0.0;
        }
        let r = cross(sub(at, self.middle(&self.pose)), n);
        self.light + dot(r, self.bend(r))
    }

    pub fn shove(&mut self, at: V3, by: V3, h: f32) {
        let r = sub(at, self.middle(&self.pose));
        let (dv, dw) = (mul(by, self.light), self.bend(cross(r, by)));
        self.v = madd(self.v, dv, 1.0 / h);
        self.w = madd(self.w, dw, 1.0 / h);
        self.travel(dv, dw);
    }

    pub fn kick(&mut self, at: V3, by: V3) {
        let r = sub(at, self.middle(&self.pose));
        (self.v, self.w) = (madd(self.v, by, self.light), add(self.w, self.bend(cross(r, by))));
    }

    pub fn bear(&mut self, at: V3, by: V3) {
        let r = sub(at, self.middle(&self.pose));
        self.load = (add(self.load.0, by), add(self.load.1, cross(r, by)));
    }

    fn travel(&mut self, move_: V3, turn: V3) {
        let c = self.middle(&self.pose);
        let spin = |a: V3| norm_or(add(a, cross(turn, a)), a);
        let (x, y) = (spin(self.pose.x), spin(self.pose.y));
        let z = norm_or(cross(x, y), Z);
        let y = cross(z, x);
        self.pose = Xf { x, y, z, t: [0.0; 3] };
        self.pose.t = sub(add(c, move_), self.pose.point(self.mid));
    }

    pub fn drift(&mut self, h: f32) {
        self.was = self.pose;
        if self.held {
            return self.travel(mul(self.start.0, h), mul(self.start.1, h));
        }
        if self.light > 0.0 {
            self.v[1] -= 9.81 * h;
        }
        self.travel(mul(self.v, h), mul(self.w, h));
    }

    pub fn change(&self, dt: f32) -> (V3, V3) {
        let g = if self.light > 0.0 { 9.81 * dt } else { 0.0 };
        (sub(madd(self.v, Y, g), self.start.0), sub(self.w, self.start.1))
    }
}
