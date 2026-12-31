const NAMES: &[&str] = &["number", "string", "boolean", "unknown", "any", "object", "never", "void", "null", "undefined", "true", "false", "Record", "Array"];

#[derive(Clone, PartialEq, Debug)]
enum T {
    Id(String),
    Str,
    Num,
    P(char),
    Arrow,
    Dots,
}

fn lex(s: &str) -> Option<Vec<T>> {
    let c: Vec<char> = s.chars().collect();
    let (mut i, mut out) = (0, Vec::new());
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch == '"' || ch == '\'' {
            let q = ch;
            i += 1;
            while i < c.len() && c[i] != q {
                i += if c[i] == '\\' { 2 } else { 1 };
            }
            if i >= c.len() {
                return None;
            }
            i += 1;
            out.push(T::Str);
        } else if ch.is_ascii_digit() || (ch == '-' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            i += 1;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            out.push(T::Num);
        } else if ch.is_ascii_alphabetic() || ch == '_' || ch == '$' {
            let st = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_' || c[i] == '$') {
                i += 1;
            }
            out.push(T::Id(c[st..i].iter().collect()));
        } else if ch == '=' && c.get(i + 1) == Some(&'>') {
            i += 2;
            out.push(T::Arrow);
        } else if ch == '.' && c.get(i + 1) == Some(&'.') && c.get(i + 2) == Some(&'.') {
            i += 3;
            out.push(T::Dots);
        } else if "{}[]()<>|&,;:?".contains(ch) {
            i += 1;
            out.push(T::P(ch));
        } else {
            return None;
        }
    }
    Some(out)
}

struct P {
    t: Vec<T>,
    i: usize,
}

impl P {
    fn peek(&self) -> Option<&T> {
        self.t.get(self.i)
    }
    fn eat(&mut self, ch: char) -> bool {
        if self.peek() == Some(&T::P(ch)) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn ty(&mut self) -> Option<()> {
        self.eat('|');
        self.post()?;
        while self.eat('|') || self.eat('&') {
            self.post()?;
        }
        Some(())
    }
    fn post(&mut self) -> Option<()> {
        self.prim()?;
        while self.peek() == Some(&T::P('[')) && self.t.get(self.i + 1) == Some(&T::P(']')) {
            self.i += 2;
        }
        Some(())
    }
    fn prim(&mut self) -> Option<()> {
        match self.peek()?.clone() {
            T::Str | T::Num => {
                self.i += 1;
                Some(())
            }
            T::Id(n) => {
                if !NAMES.contains(&n.as_str()) {
                    return None;
                }
                self.i += 1;
                if self.eat('<') {
                    self.ty()?;
                    while self.eat(',') {
                        self.ty()?;
                    }
                    if !self.eat('>') {
                        return None;
                    }
                }
                Some(())
            }
            T::P('(') => {
                self.i += 1;
                self.ty()?;
                self.eat(')').then_some(())
            }
            T::P('[') => {
                self.i += 1;
                if self.eat(']') {
                    return Some(());
                }
                loop {
                    self.eat_dots();
                    if matches!(self.peek(), Some(T::Id(_))) && matches!(self.t.get(self.i + 1), Some(T::P(':')) | Some(T::P('?'))) && !NAMES.contains(&self.id_at(self.i).as_str()) {
                        self.i += 1;
                        self.eat('?');
                        if !self.eat(':') {
                            return None;
                        }
                    }
                    self.ty()?;
                    self.eat('?');
                    if self.eat(']') {
                        return Some(());
                    }
                    if !self.eat(',') {
                        return None;
                    }
                }
            }
            T::P('{') => {
                self.i += 1;
                loop {
                    if self.eat('}') {
                        return Some(());
                    }
                    if self.eat('[') {
                        if !matches!(self.peek(), Some(T::Id(_))) {
                            return None;
                        }
                        self.i += 1;
                        if !self.eat(':') {
                            return None;
                        }
                        self.ty()?;
                        if !self.eat(']') {
                            return None;
                        }
                    } else if matches!(self.peek(), Some(T::Id(_)) | Some(T::Str) | Some(T::Num)) {
                        self.i += 1;
                    } else {
                        return None;
                    }
                    self.eat('?');
                    if !self.eat(':') {
                        return None;
                    }
                    self.ty()?;
                    if !self.eat(',') {
                        self.eat(';');
                    }
                }
            }
            _ => None,
        }
    }
    fn eat_dots(&mut self) {
        if self.peek() == Some(&T::Dots) {
            self.i += 1;
        }
    }
    fn id_at(&self, i: usize) -> String {
        match self.t.get(i) {
            Some(T::Id(s)) => s.clone(),
            _ => String::new(),
        }
    }
}

pub fn valid(s: &str) -> bool {
    let Some(t) = lex(s) else { return false };
    if t.is_empty() {
        return false;
    }
    let mut p = P { t, i: 0 };
    p.ty().is_some() && p.i == p.t.len()
}
