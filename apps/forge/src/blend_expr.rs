#[derive(Debug, Clone)]
pub enum Ex {
    Num(f64),
    Var(usize),
    Neg(Box<Ex>),
    Not(Box<Ex>),
    Bin(u8, Box<Ex>, Box<Ex>),
    Cmp(Box<Ex>, Vec<(u8, Ex)>),
    And(Box<Ex>, Box<Ex>),
    Or(Box<Ex>, Box<Ex>),
    If(Box<Ex>, Box<Ex>, Box<Ex>),
    Call(&'static str, Vec<Ex>),
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Id(String),
    Op(u8),
    Cmp(u8),
    End,
}

const FUNCS: [(&str, usize); 26] = [
    ("radians", 1), ("degrees", 1), ("abs", 1), ("fabs", 1), ("floor", 1), ("ceil", 1), ("trunc", 1), ("round", 1), ("int", 1), ("sin", 1), ("cos", 1), ("tan", 1), ("asin", 1),
    ("acos", 1), ("atan", 1), ("atan2", 2), ("exp", 1), ("log", 1), ("log", 2), ("sqrt", 1), ("pow", 2), ("fmod", 2), ("lerp", 3), ("clamp", 1), ("clamp", 3), ("smoothstep", 3),
];

struct P<'a> {
    s: &'a [u8],
    at: usize,
    tok: Tok,
    vars: &'a [&'a str],
}

impl P<'_> {
    fn next(&mut self) -> Option<()> {
        while self.at < self.s.len() && self.s[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
        let Some(&c) = self.s.get(self.at) else {
            self.tok = Tok::End;
            return Some(());
        };
        let two = self.s.get(self.at + 1).copied();
        if c.is_ascii_digit() || (c == b'.' && two.is_some_and(|d| d.is_ascii_digit())) {
            let mut e = self.at;
            while e < self.s.len() && (self.s[e].is_ascii_digit() || self.s[e] == b'.') {
                e += 1;
            }
            if e < self.s.len() && (self.s[e] == b'e' || self.s[e] == b'E') {
                let mut k = e + 1;
                if k < self.s.len() && (self.s[k] == b'+' || self.s[k] == b'-') {
                    k += 1;
                }
                if k < self.s.len() && self.s[k].is_ascii_digit() {
                    while k < self.s.len() && self.s[k].is_ascii_digit() {
                        k += 1;
                    }
                    e = k;
                }
            }
            self.tok = Tok::Num(std::str::from_utf8(&self.s[self.at..e]).ok()?.parse().ok()?);
            self.at = e;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let mut e = self.at;
            while e < self.s.len() && (self.s[e].is_ascii_alphanumeric() || self.s[e] == b'_') {
                e += 1;
            }
            self.tok = Tok::Id(String::from_utf8_lossy(&self.s[self.at..e]).into_owned());
            self.at = e;
        } else {
            let (t, n) = match (c, two) {
                (b'=', Some(b'=')) => (Tok::Cmp(0), 2),
                (b'!', Some(b'=')) => (Tok::Cmp(1), 2),
                (b'<', Some(b'=')) => (Tok::Cmp(3), 2),
                (b'>', Some(b'=')) => (Tok::Cmp(5), 2),
                (b'<', _) => (Tok::Cmp(2), 1),
                (b'>', _) => (Tok::Cmp(4), 1),
                (b'*', Some(b'*')) | (b'/', Some(b'/')) => return None,
                (b'+' | b'-' | b'*' | b'/' | b'(' | b')' | b',', _) => (Tok::Op(c), 1),
                _ => return None,
            };
            self.tok = t;
            self.at += n;
        }
        Some(())
    }

    fn is_id(&self, w: &str) -> bool {
        matches!(&self.tok, Tok::Id(s) if s == w)
    }

    fn args(&mut self) -> Option<Vec<Ex>> {
        self.next()?;
        if self.tok != Tok::Op(b'(') {
            return None;
        }
        self.next()?;
        let mut out = Vec::new();
        loop {
            out.push(self.expr()?);
            match self.tok {
                Tok::Op(b',') => self.next()?,
                Tok::Op(b')') => {
                    self.next()?;
                    return Some(out);
                }
                _ => return None,
            }
        }
    }

    fn unary(&mut self) -> Option<Ex> {
        match self.tok.clone() {
            Tok::Op(b'+') => {
                self.next()?;
                self.unary()
            }
            Tok::Op(b'-') => {
                self.next()?;
                Some(Ex::Neg(Box::new(self.unary()?)))
            }
            Tok::Op(b'(') => {
                self.next()?;
                let e = self.expr()?;
                if self.tok != Tok::Op(b')') {
                    return None;
                }
                self.next()?;
                Some(e)
            }
            Tok::Num(v) => {
                self.next()?;
                Some(Ex::Num(v))
            }
            Tok::Id(id) => {
                if let Some(i) = self.vars.iter().rposition(|v| *v == id) {
                    self.next()?;
                    return Some(Ex::Var(i));
                }
                let konst = match id.as_str() {
                    "pi" => Some(std::f64::consts::PI),
                    "True" => Some(1.0),
                    "False" => Some(0.0),
                    _ => None,
                };
                if let Some(v) = konst {
                    self.next()?;
                    return Some(Ex::Num(v));
                }
                if let Some(name) = FUNCS.iter().map(|f| f.0).chain(["min", "max"]).find(|n| *n == id) {
                    let args = self.args()?;
                    let ok = if name == "min" || name == "max" { !args.is_empty() } else { FUNCS.iter().any(|f| f.0 == name && f.1 == args.len()) };
                    return ok.then_some(Ex::Call(name, args));
                }
                None
            }
            _ => None,
        }
    }

    fn mul(&mut self) -> Option<Ex> {
        let mut e = self.unary()?;
        while let Tok::Op(op @ (b'*' | b'/')) = self.tok {
            self.next()?;
            e = Ex::Bin(op, Box::new(e), Box::new(self.unary()?));
        }
        Some(e)
    }

    fn add(&mut self) -> Option<Ex> {
        let mut e = self.mul()?;
        while let Tok::Op(op @ (b'+' | b'-')) = self.tok {
            self.next()?;
            e = Ex::Bin(op, Box::new(e), Box::new(self.mul()?));
        }
        Some(e)
    }

    fn cmp(&mut self) -> Option<Ex> {
        let first = self.add()?;
        let mut rest = Vec::new();
        while let Tok::Cmp(op) = self.tok {
            self.next()?;
            rest.push((op, self.add()?));
        }
        Some(if rest.is_empty() { first } else { Ex::Cmp(Box::new(first), rest) })
    }

    fn not(&mut self) -> Option<Ex> {
        if self.is_id("not") {
            self.next()?;
            return Some(Ex::Not(Box::new(self.not()?)));
        }
        self.cmp()
    }

    fn and(&mut self) -> Option<Ex> {
        let e = self.not()?;
        if self.is_id("and") {
            self.next()?;
            return Some(Ex::And(Box::new(e), Box::new(self.and()?)));
        }
        Some(e)
    }

    fn or(&mut self) -> Option<Ex> {
        let e = self.and()?;
        if self.is_id("or") {
            self.next()?;
            return Some(Ex::Or(Box::new(e), Box::new(self.or()?)));
        }
        Some(e)
    }

    fn expr(&mut self) -> Option<Ex> {
        let body = self.or()?;
        if self.is_id("if") {
            self.next()?;
            let cond = self.or()?;
            if !self.is_id("else") {
                return None;
            }
            self.next()?;
            return Some(Ex::If(Box::new(cond), Box::new(body), Box::new(self.expr()?)));
        }
        Some(body)
    }
}

pub fn parse(src: &str, vars: &[&str]) -> Option<Ex> {
    let mut p = P { s: src.as_bytes(), at: 0, tok: Tok::End, vars };
    p.next()?;
    let e = p.expr()?;
    (p.tok == Tok::End).then_some(e)
}

fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo { lo } else if x > hi { hi } else { x }
}

pub fn eval(e: &Ex, v: &[f64]) -> Option<f64> {
    let r = match e {
        Ex::Num(x) => *x,
        Ex::Var(i) => *v.get(*i)?,
        Ex::Neg(a) => -eval(a, v)?,
        Ex::Not(a) => (eval(a, v)? == 0.0) as u8 as f64,
        Ex::Bin(op, a, b) => {
            let (x, y) = (eval(a, v)?, eval(b, v)?);
            match op {
                b'+' => x + y,
                b'-' => x - y,
                b'*' => x * y,
                _ => {
                    if y == 0.0 {
                        return None;
                    }
                    x / y
                }
            }
        }
        Ex::Cmp(first, rest) => {
            let mut l = eval(first, v)?;
            let mut ok = true;
            for (op, r) in rest {
                let rv = eval(r, v)?;
                ok = match op {
                    0 => l == rv,
                    1 => l != rv,
                    2 => l < rv,
                    3 => l <= rv,
                    4 => l > rv,
                    _ => l >= rv,
                };
                if !ok {
                    break;
                }
                l = rv;
            }
            ok as u8 as f64
        }
        Ex::And(a, b) => {
            let x = eval(a, v)?;
            if x == 0.0 { x } else { eval(b, v)? }
        }
        Ex::Or(a, b) => {
            let x = eval(a, v)?;
            if x != 0.0 { x } else { eval(b, v)? }
        }
        Ex::If(c, a, b) => {
            if eval(c, v)? != 0.0 { eval(a, v)? } else { eval(b, v)? }
        }
        Ex::Call(name, args) => {
            let x: Vec<f64> = args.iter().map(|a| eval(a, v)).collect::<Option<_>>()?;
            match (*name, x.len()) {
                ("min", _) => x.iter().cloned().fold(f64::INFINITY, f64::min),
                ("max", _) => x.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
                ("radians", 1) => x[0].to_radians(),
                ("degrees", 1) => x[0].to_degrees(),
                ("abs" | "fabs", 1) => x[0].abs(),
                ("floor", 1) => x[0].floor(),
                ("ceil", 1) => x[0].ceil(),
                ("trunc" | "int", 1) => x[0].trunc(),
                ("round", 1) => x[0].round(),
                ("sin", 1) => x[0].sin(),
                ("cos", 1) => x[0].cos(),
                ("tan", 1) => x[0].tan(),
                ("asin", 1) => x[0].asin(),
                ("acos", 1) => x[0].acos(),
                ("atan", 1) => x[0].atan(),
                ("atan2", 2) => x[0].atan2(x[1]),
                ("exp", 1) => x[0].exp(),
                ("log", 1) => x[0].ln(),
                ("log", 2) => x[0].ln() / x[1].ln(),
                ("sqrt", 1) => x[0].sqrt(),
                ("pow", 2) => x[0].powf(x[1]),
                ("fmod", 2) => x[0] % x[1],
                ("lerp", 3) => x[0] * (1.0 - x[2]) + x[1] * x[2],
                ("clamp", 1) => clamp(x[0], 0.0, 1.0),
                ("clamp", 3) => clamp(x[0], x[1], x[2]),
                ("smoothstep", 3) => {
                    let t = clamp((x[2] - x[0]) / (x[1] - x[0]), 0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                }
                _ => return None,
            }
        }
    };
    r.is_finite().then_some(r)
}
