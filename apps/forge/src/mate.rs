use engine_api::Value;
use engine_core_base::fm;

pub type P3 = [f64; 3];

#[derive(Clone, Copy)]
pub struct Body {
    pub m: [P3; 3],
    pub t: P3,
    pub still: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Face,
    Line,
    Point,
}

#[derive(Clone, Copy)]
pub struct End {
    pub body: usize,
    pub kind: Kind,
    pub p: P3,
    pub d: P3,
    pub x: P3,
    pub r: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Mate,
    Align,
    Coaxial,
    Distance,
    Angle,
    Tangent,
    On,
    Pin,
    Hinge,
    Rail,
}

#[derive(Clone)]
pub struct Rule {
    pub what: What,
    pub a: End,
    pub b: End,
    pub gap: f64,
    pub value: Option<f64>,
    pub range: Option<[f64; 2]>,
    pub spin: Option<f64>,
    pub inside: bool,
    pub sense: f64,
}

pub struct Gear {
    pub a: usize,
    pub b: usize,
    pub ratio: f64,
    pub base: f64,
}

pub struct Row {
    pub r: f64,
    pub g: Vec<(usize, [f64; 6])>,
}

#[derive(Clone, Copy)]
struct D {
    v: f64,
    g: [f64; 12],
}

impl D {
    fn of(v: f64) -> D {
        D { v, g: [0.0; 12] }
    }
    fn lin(self, k: f64, o: D, j: f64) -> D {
        D { v: self.v * k + o.v * j, g: std::array::from_fn(|i| self.g[i] * k + o.g[i] * j) }
    }
    fn add(self, o: D) -> D {
        self.lin(1.0, o, 1.0)
    }
    fn sub(self, o: D) -> D {
        self.lin(1.0, o, -1.0)
    }
    fn mul(self, o: D) -> D {
        D { v: self.v * o.v, g: std::array::from_fn(|i| self.g[i] * o.v + o.g[i] * self.v) }
    }
    fn times(self, k: f64) -> D {
        self.lin(k, self, 0.0)
    }
    fn less(mut self, k: f64) -> D {
        self.v -= k;
        self
    }
    fn root(self) -> D {
        let v = self.v.max(0.0).sqrt();
        D { v, g: self.g.map(|g| g / (2.0 * v.max(1e-9))) }
    }
    fn atan2(self, x: D) -> D {
        let q = (self.v * self.v + x.v * x.v).max(1e-18);
        D { v: fm::atan2(self.v, x.v), g: std::array::from_fn(|i| (self.g[i] * x.v - x.g[i] * self.v) / q) }
    }
}

type D3 = [D; 3];

pub fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn norm(a: P3) -> P3 {
    let l = dot(a, a).sqrt();
    if l > 1e-300 { a.map(|x| x / l) } else { a }
}
pub fn app(m: &[P3; 3], v: P3) -> P3 {
    [0, 1, 2].map(|k| m[0][k] * v[0] + m[1][k] * v[1] + m[2][k] * v[2])
}
pub fn turn(v: P3, w: P3) -> P3 {
    let a = dot(w, w).sqrt();
    if a < 1e-300 {
        return v;
    }
    let (k, s, c) = (w.map(|x| x / a), fm::sin(a), fm::cos(a));
    let (x, d) = (cross(k, v), dot(k, v) * (1.0 - c));
    [0, 1, 2].map(|i| v[i] * c + x[i] * s + k[i] * d)
}

fn d_dot(a: &D3, b: &D3) -> D {
    a[0].mul(b[0]).add(a[1].mul(b[1])).add(a[2].mul(b[2]))
}
fn d_cross(a: &D3, b: &D3) -> D3 {
    [[1, 2], [2, 0], [0, 1]].map(|[i, j]| a[i].mul(b[j]).sub(a[j].mul(b[i])))
}
fn d_sub(a: &D3, b: &D3) -> D3 {
    [0, 1, 2].map(|k| a[k].sub(b[k]))
}
fn d_len(a: &D3) -> D {
    d_dot(a, a).root()
}

pub struct World {
    pub bodies: Vec<Body>,
    pub size: f64,
}

impl World {
    fn see(&self, body: usize, v: P3, point: bool, slot: usize) -> D3 {
        let Some(b) = self.bodies.get(body) else { return v.map(D::of) };
        let q = app(&b.m, v);
        [0, 1, 2].map(|k| {
            let mut o = D::of(q[k] + if point { b.t[k] } else { 0.0 });
            if !b.still {
                if point {
                    o.g[slot * 6 + k] = 1.0;
                }
                for w in 0..3 {
                    let mut e = [0.0; 3];
                    e[w] = 1.0;
                    o.g[slot * 6 + 3 + w] = cross(e, q)[k] / self.size;
                }
            }
            o
        })
    }

    pub fn moved(&self, step: &[f64], at: &[Option<usize>]) -> World {
        World { size: self.size, bodies: self.bodies.iter().enumerate().map(|(i, b)| match at[i] {
            None => *b,
            Some(o) => {
                let s = &step[o..o + 6];
                let w = [s[3], s[4], s[5]].map(|x| x / self.size);
                let x = norm(turn(b.m[0], w));
                let y = turn(b.m[1], w);
                let y = norm([0, 1, 2].map(|k| y[k] - x[k] * dot(x, y)));
                Body { m: [x, y, cross(x, y)], t: [0, 1, 2].map(|k| b.t[k] + s[k]), still: false }
            }
        }).collect() }
    }

    fn angle(&self, r: &Rule) -> D {
        let (xa, xb, db) = (self.see(r.a.body, r.a.x, false, 0), self.see(r.b.body, r.b.x, false, 1), self.see(r.b.body, r.b.d, false, 1));
        let yb = d_cross(&db, &xb);
        d_dot(&xa, &yb).atan2(d_dot(&xa, &xb))
    }

    fn travel(&self, r: &Rule) -> D {
        let off = d_sub(&self.see(r.a.body, r.a.p, true, 0), &self.see(r.b.body, r.b.p, true, 1));
        d_dot(&off, &self.see(r.b.body, r.b.d, false, 1)).less(r.gap)
    }

    pub fn sense(&self, r: &Rule) -> f64 {
        let d = |e: &End| self.bodies.get(e.body).map_or(e.d, |b| app(&b.m, e.d));
        if r.a.kind == Kind::Line && r.b.kind == Kind::Line { dot(d(&r.a), d(&r.b)).signum() } else { 0.0 }
    }

    pub fn value(&self, r: &Rule) -> f64 {
        if r.what == What::Rail { self.travel(r).v } else { self.angle(r).v }
    }

    fn row(&self, r: &Rule, d: D) -> Row {
        let mut g: Vec<(usize, [f64; 6])> = Vec::new();
        for (s, b) in [(0, r.a.body), (1, r.b.body)] {
            if self.bodies.get(b).is_some_and(|x| !x.still) {
                let v: [f64; 6] = std::array::from_fn(|i| d.g[s * 6 + i]);
                match g.iter_mut().find(|x| x.0 == b) {
                    Some(x) => (0..6).for_each(|i| x.1[i] += v[i]),
                    None => g.push((b, v)),
                }
            }
        }
        Row { r: d.v, g }
    }

    pub fn beyond(&self, r: &Rule) -> bool {
        let Some([lo, hi]) = r.range.filter(|_| r.value.is_none() && matches!(r.what, What::Hinge | What::Rail)) else { return false };
        let (v, mid) = (self.value(r), (lo + hi) * 0.5);
        let now = if r.what == What::Hinge { mid + wrap(v - mid) } else { v };
        now < lo || now > hi
    }

    pub fn rows(&self, r: &Rule, posed: bool, out: &mut Vec<Row>) {
        self.lines(r, posed, false, out);
    }

    pub fn lines(&self, r: &Rule, posed: bool, pin: bool, out: &mut Vec<Row>) {
        let l = self.size;
        let (pa, pb) = (self.see(r.a.body, r.a.p, true, 0), self.see(r.b.body, r.b.p, true, 1));
        let (da, db) = (self.see(r.a.body, r.a.d, false, 0), self.see(r.b.body, r.b.d, false, 1));
        let off = d_sub(&pa, &pb);
        let mut l3: Vec<D> = Vec::new();
        let same = |s: f64| [0, 1, 2].map(|k| da[k].lin(l, db[k], s * l));
        let along = || if r.sense == 0.0 { d_cross(&da, &db).map(|x| x.times(l)) } else { same(-r.sense) };
        let side = || d_cross(&off, &db);
        let high = || d_dot(&off, &db);
        let value = r.value.unwrap_or(0.0);
        match r.what {
            What::Mate => {
                l3.extend(same(1.0));
                l3.push(high().less(r.gap));
            }
            What::Align if r.a.kind == Kind::Face => {
                l3.extend(same(-1.0));
                l3.push(high().less(r.gap));
            }
            What::Align | What::Coaxial => {
                l3.extend(along());
                l3.extend(side());
            }
            What::Pin => l3.extend(off),
            What::Angle => {
                let (s, c) = (fm::sin(value), fm::cos(value));
                if s.abs() > 0.05 {
                    l3.push(d_dot(&da, &db).less(c).times(l / s));
                } else {
                    l3.extend(same(-c.signum()));
                }
            }
            What::On => match r.b.kind {
                Kind::Face => l3.push(high().less(r.gap)),
                Kind::Line if r.b.r > 0.0 => l3.push(d_len(&side()).less(r.b.r + r.gap)),
                Kind::Line => l3.extend(side()),
                Kind::Point => l3.push(d_len(&off).less(r.b.r + r.gap)),
            },
            What::Distance | What::Tangent => {
                let far = if r.what == What::Distance { value } else if r.inside { (r.a.r - r.b.r).abs() } else { r.a.r + r.b.r + r.gap };
                match (r.a.kind, r.b.kind) {
                    (Kind::Face, Kind::Face) => {
                        l3.extend(along());
                        l3.push(high().less(far));
                    }
                    (k, Kind::Face) => {
                        if k == Kind::Line {
                            l3.push(d_dot(&da, &db).times(l));
                        }
                        l3.push(high().less(far));
                    }
                    (Kind::Face, k) => {
                        if k == Kind::Line {
                            l3.push(d_dot(&da, &db).times(l));
                        }
                        l3.push(d_dot(&off, &da).times(-1.0).less(far));
                    }
                    (Kind::Line, Kind::Line) => {
                        l3.extend(along());
                        l3.push(d_len(&side()).less(far));
                    }
                    (Kind::Point, Kind::Line) => l3.push(d_len(&side()).less(far)),
                    (Kind::Line, Kind::Point) => l3.push(d_len(&d_cross(&off, &da)).less(far)),
                    _ => l3.push(d_len(&off).less(far)),
                }
            }
            What::Hinge => {
                l3.extend(along());
                l3.extend(side());
                if !r.inside {
                    l3.push(high().less(r.gap));
                }
            }
            What::Rail => {
                l3.extend(same(-1.0));
                l3.extend(side());
                l3.push(self.angle(r).times(l));
            }
        }
        if let Some(s) = r.spin {
            let a = self.angle(r);
            l3.push(a.less(a.v - wrap(a.v - s)).times(l));
        }
        if posed && matches!(r.what, What::Hinge | What::Rail) {
            let (v, k) = if r.what == What::Rail { (self.travel(r), 1.0) } else { (self.angle(r), l) };
            let round = r.what == What::Hinge;
            if let Some(x) = r.value {
                l3.push(v.less(if round { v.v - wrap(v.v - x) } else { x }).times(k));
            } else if let Some([lo, hi]) = r.range {
                let mid = (lo + hi) * 0.5;
                let now = if round { mid + wrap(v.v - mid) } else { v.v };
                if pin && now >= lo && now <= hi {
                    let to = if now - lo < hi - now { lo } else { hi };
                    l3.push(v.less(v.v - (now - to)).times(k));
                }
                if now < lo || now > hi {
                    let to = if now < lo { lo } else { hi };
                    l3.push(v.less(v.v - (now - to)).times(k));
                }
            }
        }
        out.extend(l3.into_iter().map(|d| self.row(r, d)));
    }

    pub fn geared(&self, g: &Gear, rules: &[Rule]) -> Row {
        let one = |i: usize| {
            let r = &rules[i];
            let (v, k) = if r.what == What::Rail { (self.travel(r), 1.0) } else { (self.angle(r), self.size) };
            (self.row(r, v), k, r.what != What::Rail)
        };
        let ((a, _, _), (b, k, round)) = (one(g.a), one(g.b));
        let miss = b.r - a.r * g.ratio - g.base;
        let mut row = Row { r: if round { wrap(miss) } else { miss } * k, g: b.g.into_iter().map(|(i, v)| (i, v.map(|x| x * k))).collect() };
        for (i, v) in a.g {
            let v = v.map(|x| -x * g.ratio * k);
            match row.g.iter_mut().find(|x| x.0 == i) {
                Some(x) => (0..6).for_each(|j| x.1[j] += v[j]),
                None => row.g.push((i, v)),
            }
        }
        row
    }

    pub fn pulled(&self, body: usize, p: P3, to: P3, k: f64) -> Vec<Row> {
        let e = End { body, kind: Kind::Point, p, d: [0.0; 3], x: [0.0; 3], r: 0.0 };
        let r = Rule { what: What::Pin, a: e, b: End { body: usize::MAX, p: to, ..e }, gap: 0.0, value: None, range: None, spin: None, inside: false, sense: 0.0 };
        let mut out = Vec::new();
        self.rows(&r, false, &mut out);
        out.iter_mut().for_each(|r| {
            r.r *= k;
            r.g.iter_mut().for_each(|x| x.1.iter_mut().for_each(|v| *v *= k));
        });
        out
    }
}

pub fn wrap(a: f64) -> f64 {
    a - fm::round(a / std::f64::consts::TAU) * std::f64::consts::TAU
}

pub fn v3(v: &Value) -> P3 {
    [0, 1, 2].map(|k| v[k].as_f64().unwrap_or(0.0))
}
