// SPDX-License-Identifier: MIT
//! Number expressions in scene files: `"$x0 + $w + 8"`, `"max($a, 2) * 3"`, `"-($h / 2)"`.
//! Variables come from the file's and the scene's `vars` (resolved lazily, so their order does not
//! matter; cycles are reported) plus the built-ins `$W` and `$H`.
use super::model::Num;
use indexmap::IndexMap;
use std::cell::RefCell;
use std::collections::HashMap;

pub struct Env<'a> {
    file: &'a IndexMap<String, Num>,
    scene: Option<&'a IndexMap<String, Num>>,
    builtins: Vec<(&'static str, f64)>,
    cache: RefCell<HashMap<String, f64>>,
    stack: RefCell<Vec<String>>,
}

impl<'a> Env<'a> {
    pub fn new(file: &'a IndexMap<String, Num>, scene: Option<&'a IndexMap<String, Num>>, w: f64, h: f64) -> Env<'a> {
        Env { file, scene, builtins: vec![("W", w), ("H", h)], cache: RefCell::default(), stack: RefCell::default() }
    }

    pub fn eval(&self, n: &Num) -> Result<f64, String> {
        match n {
            Num::Lit(v) => Ok(*v),
            Num::Expr(s) => {
                let mut p = Parser { s: s.as_bytes(), i: 0, env: self };
                let v = p.expr()?;
                p.ws();
                if p.i < p.s.len() {
                    return Err(format!("unexpected `{}` in expression {s:?}", &s[p.i..]));
                }
                if !v.is_finite() {
                    return Err(format!("expression {s:?} is not a finite number"));
                }
                Ok(v)
            }
        }
    }

    fn var(&self, name: &str) -> Result<f64, String> {
        if let Some(v) = self.cache.borrow().get(name) {
            return Ok(*v);
        }
        // scene vars shadow file vars; a scene var's expression sees the scene scope too
        let def = self.scene.and_then(|s| s.get(name)).or_else(|| self.file.get(name));
        let Some(def) = def else {
            if let Some((_, v)) = self.builtins.iter().find(|(n, _)| *n == name) {
                return Ok(*v);
            }
            let names: Vec<&str> = self.scene.into_iter().flat_map(|m| m.keys()).chain(self.file.keys()).map(|s| s.as_str()).chain(["W", "H"]).collect();
            let hint = super::suggest(name, &names).map(|s| format!(" (did you mean ${s}?)")).unwrap_or_default();
            return Err(format!("unknown variable ${name}{hint}"));
        };
        if self.stack.borrow().iter().any(|n| n == name) {
            let mut chain = self.stack.borrow().clone();
            chain.push(name.to_string());
            return Err(format!("variables refer to each other in a loop: ${}", chain.join(" -> $")));
        }
        self.stack.borrow_mut().push(name.to_string());
        let r = self.eval(def).map_err(|e| format!("in variable ${name}: {e}"));
        self.stack.borrow_mut().pop();
        let v = r?;
        self.cache.borrow_mut().insert(name.to_string(), v);
        Ok(v)
    }
}

struct Parser<'e, 'a> {
    s: &'e [u8],
    i: usize,
    env: &'e Env<'a>,
}

impl Parser<'_, '_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }
    fn src(&self) -> String {
        String::from_utf8_lossy(self.s).into_owned()
    }
    // expr := term (('+' | '-') term)*
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        while let Some(c @ (b'+' | b'-')) = self.peek() {
            self.i += 1;
            let r = self.term()?;
            v = if c == b'+' { v + r } else { v - r };
        }
        Ok(v)
    }
    // term := unary (('*' | '/' | '%') unary)*
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        while let Some(c @ (b'*' | b'/' | b'%')) = self.peek() {
            self.i += 1;
            let r = self.unary()?;
            v = match c {
                b'*' => v * r,
                b'/' => v / r,
                _ => v % r,
            };
        }
        Ok(v)
    }
    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'-') => {
                self.i += 1;
                Ok(-self.unary()?)
            }
            Some(b'+') => {
                self.i += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }
    fn ident(&mut self) -> String {
        let st = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_') {
            self.i += 1;
        }
        String::from_utf8_lossy(&self.s[st..self.i]).into_owned()
    }
    fn atom(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'(') => {
                self.i += 1;
                let v = self.expr()?;
                if self.peek() != Some(b')') {
                    return Err(format!("missing `)` in expression {:?}", self.src()));
                }
                self.i += 1;
                Ok(v)
            }
            Some(b'$') => {
                self.i += 1;
                let name = self.ident();
                if name.is_empty() {
                    return Err(format!("`$` must be followed by a variable name in {:?}", self.src()));
                }
                self.env.var(&name)
            }
            Some(c) if c.is_ascii_digit() || c == b'.' => {
                let st = self.i;
                while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.') {
                    self.i += 1;
                }
                let t = std::str::from_utf8(&self.s[st..self.i]).unwrap();
                t.parse().map_err(|_| format!("bad number `{t}` in {:?}", self.src()))
            }
            Some(c) if c.is_ascii_alphabetic() => {
                let name = self.ident();
                if self.peek() != Some(b'(') {
                    return Err(format!("unknown word `{name}` in {:?} (variables need a `$`, e.g. ${name})", self.src()));
                }
                self.i += 1;
                let mut args = vec![self.expr()?];
                while self.peek() == Some(b',') {
                    self.i += 1;
                    args.push(self.expr()?);
                }
                if self.peek() != Some(b')') {
                    return Err(format!("missing `)` after {name}(…) in {:?}", self.src()));
                }
                self.i += 1;
                let one = |f: fn(f64) -> f64| if args.len() == 1 { Ok(f(args[0])) } else { Err(format!("{name}() takes 1 argument")) };
                match name.as_str() {
                    "min" => Ok(args.iter().copied().fold(f64::INFINITY, f64::min)),
                    "max" => Ok(args.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
                    "round" => one(f64::round),
                    "floor" => one(f64::floor),
                    "ceil" => one(f64::ceil),
                    "abs" => one(f64::abs),
                    _ => {
                        let hint = super::suggest(&name, &["min", "max", "round", "floor", "ceil", "abs"]).map(|s| format!(" (did you mean {s}?)")).unwrap_or_default();
                        Err(format!("unknown function {name}(){hint}"))
                    }
                }
            }
            Some(c) => Err(format!("unexpected `{}` in expression {:?}", c as char, self.src())),
            None => Err(format!("expression {:?} ends too early", self.src())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(pairs: &[(&str, Num)]) -> IndexMap<String, Num> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }
    #[test]
    fn evaluates() {
        let f = m(&[("a", Num::Lit(2.0)), ("b", Num::Expr("$a * 10 + 1".into())), ("c", Num::Expr("$d".into())), ("d", Num::Lit(7.0))]);
        let e = Env::new(&f, None, 1920.0, 1080.0);
        let ev = |s: &str| e.eval(&Num::Expr(s.into()));
        assert_eq!(ev("1 + 2 * 3").unwrap(), 7.0);
        assert_eq!(ev("(1 + 2) * 3").unwrap(), 9.0);
        assert_eq!(ev("-$a + $b").unwrap(), 19.0);
        assert_eq!(ev("$c").unwrap(), 7.0);
        assert_eq!(ev("$W / 2 - 10").unwrap(), 950.0);
        assert_eq!(ev("max(1, $a, 3) + min(4, 5) + round(2.5) + abs(-1)").unwrap(), 11.0);
        assert!(ev("$aa").unwrap_err().contains("did you mean $a"));
        assert!(ev("1 +").is_err());
        assert!(ev("2 3").is_err());
    }
    #[test]
    fn detects_cycles_and_scopes() {
        let f = m(&[("x", Num::Expr("$y + 1".into())), ("y", Num::Expr("$x".into())), ("k", Num::Lit(1.0))]);
        let s = m(&[("k", Num::Lit(5.0)), ("j", Num::Expr("$k * 2".into()))]);
        let e = Env::new(&f, Some(&s), 0.0, 0.0);
        assert!(e.eval(&Num::Expr("$x".into())).unwrap_err().contains("loop"));
        assert_eq!(e.eval(&Num::Expr("$j".into())).unwrap(), 10.0);
    }
}
