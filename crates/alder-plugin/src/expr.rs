//! The plugin expression language: pure, total, unit-checked.
//!
//! Numbers (optionally with a unit, `70[ft/s]`), names, `+ - * / ^`, comparisons, `and or not`,
//! and `min max abs sqrt if(c,a,b) interp(x, x0,y0, x1,y1, ...)`. No loops, no recursion, no
//! I/O. Expressions are limited in length and nesting, so evaluation always terminates quickly.
//! Values are SI inside; a name carries the dimension of its declared unit.

use crate::units::{parse_unit, Dim};
use std::collections::BTreeMap;

pub const MAX_LEN: usize = 2000;
pub const MAX_DEPTH: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum Ast {
    Num(f64, Dim),
    Name(String),
    Neg(Box<Ast>),
    Not(Box<Ast>),
    Bin(char, Box<Ast>, Box<Ast>),
    /// Comparison or boolean operator spelled out: `<`, `<=`, `>`, `>=`, `==`, `!=`, `&` (and), `|` (or).
    Cmp(&'static str, Box<Ast>, Box<Ast>),
    Call(String, Vec<Ast>),
}

/// A value: number with dimension, or boolean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Val {
    Num(f64, Dim),
    Bool(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Num(Dim),
    Bool,
}

impl Ty {
    pub fn describe(self) -> String {
        match self {
            Ty::Num(d) => d.describe(),
            Ty::Bool => "true/false".into(),
        }
    }
}

// ---- parsing ----

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Id(String),
    Unit(String),
    Op(&'static str),
}

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || ch == '.' {
            let st = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            if i < c.len() && (c[i] == 'e' || c[i] == 'E') {
                let mut j = i + 1;
                if j < c.len() && (c[j] == '+' || c[j] == '-') {
                    j += 1;
                }
                if j < c.len() && c[j].is_ascii_digit() {
                    while j < c.len() && c[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            let t: String = c[st..i].iter().collect();
            out.push(Tok::Num(
                t.parse().map_err(|_| format!("bad number '{t}'"))?,
            ));
            if i < c.len() && c[i] == '[' {
                let end = c[i..]
                    .iter()
                    .position(|x| *x == ']')
                    .ok_or("missing ']' after unit")?;
                out.push(Tok::Unit(c[i + 1..i + end].iter().collect()));
                i += end + 1;
            }
        } else if ch.is_ascii_alphabetic() || ch == '_' {
            let st = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tok::Id(c[st..i].iter().collect()));
        } else {
            let two: String = c[i..(i + 2).min(c.len())].iter().collect();
            let op = ["<=", ">=", "==", "!="]
                .into_iter()
                .find(|o| *o == two)
                .or_else(|| {
                    ["+", "-", "*", "/", "^", "(", ")", ",", "<", ">"]
                        .into_iter()
                        .find(|o| o.starts_with(ch))
                })
                .ok_or_else(|| format!("unexpected character '{ch}'"))?;
            i += op.len();
            out.push(Tok::Op(op));
        }
    }
    Ok(out)
}

struct P {
    t: Vec<Tok>,
    i: usize,
    depth: usize,
}

impl P {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }
    fn op(&mut self, o: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Op(x)) if *x == o) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn kw(&mut self, k: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Id(x)) if x == k) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn enter(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            Err(format!("nested deeper than {MAX_DEPTH} levels"))
        } else {
            Ok(())
        }
    }
    fn or(&mut self) -> Result<Ast, String> {
        self.enter()?;
        let mut l = self.and()?;
        while self.kw("or") {
            l = Ast::Cmp("|", Box::new(l), Box::new(self.and()?));
        }
        self.depth -= 1;
        Ok(l)
    }
    fn and(&mut self) -> Result<Ast, String> {
        let mut l = self.not()?;
        while self.kw("and") {
            l = Ast::Cmp("&", Box::new(l), Box::new(self.not()?));
        }
        Ok(l)
    }
    fn not(&mut self) -> Result<Ast, String> {
        if self.kw("not") {
            self.enter()?;
            let r = Ast::Not(Box::new(self.not()?));
            self.depth -= 1;
            return Ok(r);
        }
        self.cmp()
    }
    fn cmp(&mut self) -> Result<Ast, String> {
        let l = self.add()?;
        for o in ["<=", ">=", "==", "!=", "<", ">"] {
            if self.op(o) {
                return Ok(Ast::Cmp(o, Box::new(l), Box::new(self.add()?)));
            }
        }
        Ok(l)
    }
    fn add(&mut self) -> Result<Ast, String> {
        let mut l = self.mul()?;
        loop {
            let o = if self.op("+") {
                '+'
            } else if self.op("-") {
                '-'
            } else {
                return Ok(l);
            };
            l = Ast::Bin(o, Box::new(l), Box::new(self.mul()?));
        }
    }
    fn mul(&mut self) -> Result<Ast, String> {
        let mut l = self.unary()?;
        loop {
            let o = if self.op("*") {
                '*'
            } else if self.op("/") {
                '/'
            } else {
                return Ok(l);
            };
            l = Ast::Bin(o, Box::new(l), Box::new(self.unary()?));
        }
    }
    fn unary(&mut self) -> Result<Ast, String> {
        if self.op("-") {
            self.enter()?;
            let r = Ast::Neg(Box::new(self.unary()?));
            self.depth -= 1;
            return Ok(r);
        }
        self.pow()
    }
    fn pow(&mut self) -> Result<Ast, String> {
        let b = self.primary()?;
        if self.op("^") {
            self.enter()?;
            let e = self.unary()?; // right associative, allows 2^-1
            self.depth -= 1;
            return Ok(Ast::Bin('^', Box::new(b), Box::new(e)));
        }
        Ok(b)
    }
    fn primary(&mut self) -> Result<Ast, String> {
        match self.t.get(self.i).cloned() {
            Some(Tok::Num(n)) => {
                self.i += 1;
                if let Some(Tok::Unit(u)) = self.peek().cloned() {
                    self.i += 1;
                    let (sc, d) = parse_unit(&u)?;
                    return Ok(Ast::Num(n * sc, d));
                }
                Ok(Ast::Num(n, Dim::NONE))
            }
            Some(Tok::Id(name)) => {
                self.i += 1;
                if self.op("(") {
                    self.enter()?;
                    let mut args = Vec::new();
                    if !self.op(")") {
                        loop {
                            args.push(self.or()?);
                            if self.op(")") {
                                break;
                            }
                            if !self.op(",") {
                                return Err("expected ',' or ')'".into());
                            }
                        }
                    }
                    self.depth -= 1;
                    return Ok(Ast::Call(name, args));
                }
                if matches!(name.as_str(), "and" | "or" | "not") {
                    return Err(format!("'{name}' is not allowed here"));
                }
                Ok(Ast::Name(name))
            }
            Some(Tok::Op("(")) => {
                self.i += 1;
                let e = self.or()?;
                if !self.op(")") {
                    return Err("missing ')'".into());
                }
                Ok(e)
            }
            Some(t) => Err(format!("unexpected {t:?}")),
            None => Err("expression ends too early".into()),
        }
    }
}

pub fn parse(s: &str) -> Result<Ast, String> {
    if s.len() > MAX_LEN {
        return Err(format!("longer than {MAX_LEN} characters"));
    }
    let mut p = P {
        t: lex(s)?,
        i: 0,
        depth: 0,
    };
    let e = p.or()?;
    if p.i != p.t.len() {
        return Err(format!("unexpected {:?}", p.t[p.i]));
    }
    Ok(e)
}

// ---- type check ----

pub type Scope = BTreeMap<String, Dim>;

fn num(t: Ty, what: &str) -> Result<Dim, String> {
    match t {
        Ty::Num(d) => Ok(d),
        Ty::Bool => Err(format!("{what} must be a number, not true/false")),
    }
}

fn int_literal(a: &Ast) -> Option<i8> {
    match a {
        Ast::Num(n, d) if *d == Dim::NONE && n.fract() == 0.0 && n.abs() <= 8.0 => Some(*n as i8),
        Ast::Neg(x) => int_literal(x).map(|v| -v),
        _ => None,
    }
}

pub fn type_of(a: &Ast, sc: &Scope) -> Result<Ty, String> {
    Ok(match a {
        Ast::Num(_, d) => Ty::Num(*d),
        Ast::Name(n) => Ty::Num(*sc.get(n).ok_or_else(|| format!("unknown name '{n}'"))?),
        Ast::Neg(x) => Ty::Num(num(type_of(x, sc)?, "operand of '-'")?),
        Ast::Not(x) => match type_of(x, sc)? {
            Ty::Bool => Ty::Bool,
            _ => return Err("'not' needs a true/false operand".into()),
        },
        Ast::Bin(o, l, r) => {
            let (dl, dr) = (
                num(type_of(l, sc)?, "operand")?,
                num(type_of(r, sc)?, "operand")?,
            );
            match o {
                '+' | '-' if dl != dr => {
                    return Err(format!(
                        "cannot {} {} and {}",
                        if *o == '+' { "add" } else { "subtract" },
                        dl.describe(),
                        dr.describe()
                    ))
                }
                '+' | '-' => Ty::Num(dl),
                '*' => Ty::Num(dl.times(dr)),
                '/' => Ty::Num(dl.over(dr)),
                _ => {
                    if dr != Dim::NONE {
                        return Err("an exponent must be dimensionless".into());
                    }
                    if dl == Dim::NONE {
                        Ty::Num(Dim::NONE)
                    } else {
                        let n = int_literal(r).ok_or(
                            "a value with a unit can only be raised to an integer written in the expression",
                        )?;
                        Ty::Num(dl.pow(n))
                    }
                }
            }
        }
        Ast::Cmp(o, l, r) => {
            let (tl, tr) = (type_of(l, sc)?, type_of(r, sc)?);
            if *o == "&" || *o == "|" {
                if tl != Ty::Bool || tr != Ty::Bool {
                    return Err("'and'/'or' need true/false operands".into());
                }
            } else if tl != tr || tl == Ty::Bool {
                return Err(format!(
                    "cannot compare {} with {}",
                    tl.describe(),
                    tr.describe()
                ));
            }
            Ty::Bool
        }
        Ast::Call(f, args) => {
            let tys: Vec<Ty> = args
                .iter()
                .map(|x| type_of(x, sc))
                .collect::<Result<_, _>>()?;
            let arity = |n: usize| {
                if tys.len() == n {
                    Ok(())
                } else {
                    Err(format!("{f} takes {n} argument(s), got {}", tys.len()))
                }
            };
            match f.as_str() {
                "abs" => {
                    arity(1)?;
                    Ty::Num(num(tys[0], "argument")?)
                }
                "sqrt" => {
                    arity(1)?;
                    Ty::Num(
                        num(tys[0], "argument")?
                            .sqrt()
                            .ok_or("sqrt of a unit with an odd exponent")?,
                    )
                }
                "min" | "max" => {
                    arity(2)?;
                    if tys[0] != tys[1] || tys[0] == Ty::Bool {
                        return Err(format!("{f} needs two numbers with the same unit"));
                    }
                    tys[0]
                }
                "if" => {
                    arity(3)?;
                    if tys[0] != Ty::Bool {
                        return Err("if needs a true/false condition first".into());
                    }
                    if tys[1] != tys[2] {
                        return Err("both branches of if must have the same unit".into());
                    }
                    tys[1]
                }
                "interp" => {
                    if tys.len() < 5 || tys.len() % 2 != 1 {
                        return Err(
                            "interp(x, x0, y0, x1, y1, ...) needs at least two points".into()
                        );
                    }
                    let dx = num(tys[0], "x")?;
                    let dy = num(tys[2], "y")?;
                    for (k, t) in tys.iter().enumerate().skip(1) {
                        if *t != Ty::Num(if k % 2 == 1 { dx } else { dy }) {
                            return Err("interp points must have consistent units".into());
                        }
                    }
                    Ty::Num(dy)
                }
                _ => return Err(format!("unknown function '{f}'")),
            }
        }
    })
}

// ---- evaluation ----

pub type Env = BTreeMap<String, Val>;

fn n(v: Val) -> Result<(f64, Dim), String> {
    match v {
        Val::Num(x, d) => Ok((x, d)),
        Val::Bool(_) => Err("expected a number".into()),
    }
}

fn fin(x: f64) -> Result<f64, String> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err("result is not a finite number (division by zero or overflow)".into())
    }
}

pub fn eval(a: &Ast, env: &Env) -> Result<Val, String> {
    Ok(match a {
        Ast::Num(x, d) => Val::Num(*x, *d),
        Ast::Name(k) => *env.get(k).ok_or_else(|| format!("no value for '{k}'"))?,
        Ast::Neg(x) => {
            let (v, d) = n(eval(x, env)?)?;
            Val::Num(-v, d)
        }
        Ast::Not(x) => match eval(x, env)? {
            Val::Bool(b) => Val::Bool(!b),
            _ => return Err("expected true/false".into()),
        },
        Ast::Bin(o, l, r) => {
            let ((x, dl), (y, dr)) = (n(eval(l, env)?)?, n(eval(r, env)?)?);
            match o {
                '+' => Val::Num(fin(x + y)?, dl),
                '-' => Val::Num(fin(x - y)?, dl),
                '*' => Val::Num(fin(x * y)?, dl.times(dr)),
                '/' => Val::Num(fin(x / y)?, dl.over(dr)),
                _ => {
                    let d = if dl == Dim::NONE {
                        Dim::NONE
                    } else {
                        dl.pow(int_literal(r).unwrap_or(1))
                    };
                    Val::Num(fin(x.powf(y))?, d)
                }
            }
        }
        Ast::Cmp(o, l, r) => {
            let (a, b) = (eval(l, env)?, eval(r, env)?);
            Val::Bool(match (*o, a, b) {
                ("&", Val::Bool(p), Val::Bool(q)) => p && q,
                ("|", Val::Bool(p), Val::Bool(q)) => p || q,
                (_, Val::Num(p, _), Val::Num(q, _)) => match *o {
                    "<" => p < q,
                    "<=" => p <= q,
                    ">" => p > q,
                    ">=" => p >= q,
                    "==" => p == q,
                    _ => p != q,
                },
                _ => return Err("cannot compare these values".into()),
            })
        }
        Ast::Call(f, args) => {
            let v: Vec<Val> = args
                .iter()
                .map(|x| eval(x, env))
                .collect::<Result<_, _>>()?;
            match f.as_str() {
                "abs" => {
                    let (x, d) = n(v[0])?;
                    Val::Num(x.abs(), d)
                }
                "sqrt" => {
                    let (x, d) = n(v[0])?;
                    if x < 0.0 {
                        return Err("sqrt of a negative number".into());
                    }
                    Val::Num(x.sqrt(), d.sqrt().unwrap_or(d))
                }
                "min" | "max" => {
                    let ((x, d), (y, _)) = (n(v[0])?, n(v[1])?);
                    Val::Num(if f == "min" { x.min(y) } else { x.max(y) }, d)
                }
                "if" => match v[0] {
                    Val::Bool(true) => v[1],
                    Val::Bool(false) => v[2],
                    _ => return Err("if needs a true/false condition".into()),
                },
                _ => {
                    // interp
                    let (x, _) = n(v[0])?;
                    let pts: Vec<(f64, f64)> = v[1..]
                        .chunks(2)
                        .map(|c| Ok((n(c[0])?.0, n(c[1])?.0)))
                        .collect::<Result<_, String>>()?;
                    let dy = n(v[2])?.1;
                    if pts.windows(2).any(|w| w[1].0 <= w[0].0) {
                        return Err("interp x values must increase".into());
                    }
                    let y = if x <= pts[0].0 {
                        pts[0].1
                    } else if x >= pts[pts.len() - 1].0 {
                        pts[pts.len() - 1].1
                    } else {
                        let k = pts.windows(2).position(|w| x <= w[1].0).unwrap_or(0);
                        let (a, b) = (pts[k], pts[k + 1]);
                        a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
                    };
                    Val::Num(y, dy)
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &str, vars: &[(&str, f64, &str)]) -> Result<Val, String> {
        let a = parse(s)?;
        let mut sc = Scope::new();
        let mut env = Env::new();
        for (k, v, u) in vars {
            let (scale, d) = parse_unit(u)?;
            sc.insert(k.to_string(), d);
            env.insert(k.to_string(), Val::Num(v * scale, d));
        }
        type_of(&a, &sc)?;
        eval(&a, &env)
    }

    fn num_of(v: Val) -> f64 {
        match v {
            Val::Num(x, _) => x,
            _ => panic!("not a number"),
        }
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(num_of(run("1 + 2 * 3 ^ 2", &[]).unwrap()), 19.0);
        assert_eq!(num_of(run("-2 ^ 2", &[]).unwrap()), -4.0);
        assert_eq!(num_of(run("2 ^ -1", &[]).unwrap()), 0.5);
        assert_eq!(num_of(run("min(3, max(1, 2))", &[]).unwrap()), 2.0);
        assert_eq!(num_of(run("if(1 < 2, 10, 20)", &[]).unwrap()), 10.0);
        assert_eq!(
            num_of(run("interp(1.5, 1, 10, 2, 20, 3, 40)", &[]).unwrap()),
            15.0
        );
        assert_eq!(num_of(run("interp(9, 1, 10, 2, 20)", &[]).unwrap()), 20.0);
    }

    #[test]
    fn units_convert_and_compare() {
        // 70 ft/s is 21.336 m/s
        let v = run("v >= 21[m/s] and v < 22[m/s]", &[("v", 70.0, "ft/s")]).unwrap();
        assert_eq!(v, Val::Bool(true));
        let v = run("sqrt(a / 1[m^2])", &[("a", 16.0, "m^2")]).unwrap();
        assert_eq!(num_of(v), 4.0);
    }

    #[test]
    fn unit_mismatch_is_an_error() {
        let e = run("m + v", &[("m", 1.0, "kg"), ("v", 1.0, "m/s")]).unwrap_err();
        assert!(e.contains("cannot add"), "{e}");
        assert!(run("v >= 1", &[("v", 1.0, "m/s")])
            .unwrap_err()
            .contains("cannot compare"));
        assert!(run("v ^ n", &[("v", 1.0, "m"), ("n", 2.0, "1")]).is_err());
    }

    #[test]
    fn errors_are_reported_not_panics() {
        assert!(run("1 +", &[]).is_err());
        assert!(run("1 / 0", &[]).unwrap_err().contains("finite"));
        assert!(run("foo + 1", &[]).unwrap_err().contains("unknown name"));
        assert!(run("sqrt(-1)", &[]).unwrap_err().contains("negative"));
        assert!(run("1 $ 2", &[]).is_err());
        assert!(run("bar(1)", &[]).unwrap_err().contains("unknown function"));
        assert!(run(&"(".repeat(200), &[]).is_err());
        assert!(run(&"1+".repeat(3000), &[]).is_err());
    }
}
