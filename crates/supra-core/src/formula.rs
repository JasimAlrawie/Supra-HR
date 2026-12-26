//! Safe, sandboxed pay-component formula evaluator.
//! Allowlist only: + - * / parentheses, unary minus, min/max/round/abs.
//! No eval, no function calls into the host, bounded recursion depth.
//! Values are fixed-point (scale 10_000) i128 internally, so
//! `BASIC * 0.10` is exact integer math, never f64.

use crate::money::{div_round, Iqd, RoundingMode};
use std::collections::HashMap;
use thiserror::Error;

const SCALE: i128 = 10_000;
const MAX_DEPTH: usize = 64;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FormulaError {
    #[error("unexpected character in formula: {0}")]
    BadChar(char),
    #[error("unexpected end of formula")]
    UnexpectedEnd,
    #[error("unexpected token in formula")]
    UnexpectedToken,
    #[error("unknown variable: {0}")]
    UnknownVariable(String),
    #[error("unknown function: {0}")]
    UnknownFunction(String),
    #[error("division by zero in formula")]
    DivByZero,
    #[error("formula is nested too deeply")]
    TooDeep,
    #[error("formula result overflow")]
    Overflow,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(i128),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Comma,
}

fn tokenize(input: &str) -> Result<Vec<Token>, FormulaError> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            c if c.is_whitespace() => i += 1,
            '+' => { tokens.push(Token::Plus); i += 1; }
            '-' => { tokens.push(Token::Minus); i += 1; }
            '*' => { tokens.push(Token::Star); i += 1; }
            '/' => { tokens.push(Token::Slash); i += 1; }
            '(' => { tokens.push(Token::LParen); i += 1; }
            ')' => { tokens.push(Token::RParen); i += 1; }
            ',' => { tokens.push(Token::Comma); i += 1; }
            c if c.is_ascii_digit() || c == '.' => {
                let start = i;
                let mut seen_dot = false;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    if chars[i] == '.' {
                        if seen_dot { return Err(FormulaError::BadChar('.')); }
                        seen_dot = true;
                    }
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                tokens.push(Token::Num(parse_fixed(&text)?));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                tokens.push(Token::Ident(text.to_ascii_uppercase()));
            }
            other => return Err(FormulaError::BadChar(other)),
        }
    }
    Ok(tokens)
}

fn parse_fixed(text: &str) -> Result<i128, FormulaError> {
    let (whole, frac) = match text.split_once('.') {
        Some((w, f)) => (w, f),
        None => (text, ""),
    };
    let whole: i128 = if whole.is_empty() { 0 } else {
        whole.parse().map_err(|_| FormulaError::Overflow)?
    };
    let mut frac_scaled: i128 = 0;
    let mut place = SCALE / 10;
    for ch in frac.chars().take(4) {
        let d = ch.to_digit(10).ok_or(FormulaError::BadChar(ch))? as i128;
        frac_scaled += d * place;
        place /= 10;
    }
    // 5th+ fractional digit: round half up at the 4th place.
    if let Some(ch) = frac.chars().nth(4) {
        if ch.to_digit(10).unwrap_or(0) >= 5 {
            frac_scaled += 1;
        }
    }
    whole.checked_mul(SCALE)
        .and_then(|w| w.checked_add(frac_scaled))
        .ok_or(FormulaError::Overflow)
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(i128),
    Var(String),
    Neg(Box<Expr>),
    Bin(Box<Expr>, Op, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op { Add, Sub, Mul, Div }

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> { self.tokens.get(self.pos) }
    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() { self.pos += 1; }
        t
    }
    fn expect(&mut self, t: &Token) -> Result<(), FormulaError> {
        if self.next().as_ref() == Some(t) { Ok(()) } else { Err(FormulaError::UnexpectedToken) }
    }

    fn expr(&mut self, depth: usize) -> Result<Expr, FormulaError> {
        if depth > MAX_DEPTH { return Err(FormulaError::TooDeep); }
        let mut lhs = self.term(depth + 1)?;
        loop {
            let op = match self.peek() {
                Some(Token::Plus) => Op::Add,
                Some(Token::Minus) => Op::Sub,
                _ => break,
            };
            self.next();
            let rhs = self.term(depth + 1)?;
            lhs = Expr::Bin(Box::new(lhs), op, Box::new(rhs));
        }
        Ok(lhs)
    }
    fn term(&mut self, depth: usize) -> Result<Expr, FormulaError> {
        let mut lhs = self.factor(depth + 1)?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => Op::Mul,
                Some(Token::Slash) => Op::Div,
                _ => break,
            };
            self.next();
            let rhs = self.factor(depth + 1)?;
            lhs = Expr::Bin(Box::new(lhs), op, Box::new(rhs));
        }
        Ok(lhs)
    }
    fn factor(&mut self, depth: usize) -> Result<Expr, FormulaError> {
        if depth > MAX_DEPTH { return Err(FormulaError::TooDeep); }
        match self.next() {
            Some(Token::Minus) => Ok(Expr::Neg(Box::new(self.factor(depth + 1)?))),
            Some(Token::Plus) => self.factor(depth + 1),
            Some(Token::Num(n)) => Ok(Expr::Num(n)),
            Some(Token::LParen) => {
                let e = self.expr(depth + 1)?;
                self.expect(&Token::RParen)?;
                Ok(e)
            }
            Some(Token::Ident(name)) => {
                if self.peek() == Some(&Token::LParen) {
                    self.next();
                    let mut args = Vec::new();
                    if self.peek() != Some(&Token::RParen) {
                        loop {
                            args.push(self.expr(depth + 1)?);
                            if self.peek() == Some(&Token::Comma) {
                                self.next();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect(&Token::RParen)?;
                    match name.as_str() {
                        "MIN" | "MAX" | "ROUND" | "ABS" => Ok(Expr::Call(name, args)),
                        _ => Err(FormulaError::UnknownFunction(name)),
                    }
                } else {
                    Ok(Expr::Var(name))
                }
            }
            Some(_) => Err(FormulaError::UnexpectedToken),
            None => Err(FormulaError::UnexpectedEnd),
        }
    }
}

fn eval(expr: &Expr, vars: &HashMap<String, i64>, depth: usize) -> Result<i128, FormulaError> {
    if depth > MAX_DEPTH { return Err(FormulaError::TooDeep); }
    match expr {
        Expr::Num(n) => Ok(*n),
        Expr::Var(name) => vars
            .get(name)
            .map(|v| i128::from(*v) * SCALE)
            .ok_or_else(|| FormulaError::UnknownVariable(name.clone())),
        Expr::Neg(e) => Ok(-eval(e, vars, depth + 1)?),
        Expr::Bin(l, op, r) => {
            let a = eval(l, vars, depth + 1)?;
            let b = eval(r, vars, depth + 1)?;
            match op {
                Op::Add => a.checked_add(b).ok_or(FormulaError::Overflow),
                Op::Sub => a.checked_sub(b).ok_or(FormulaError::Overflow),
                Op::Mul => a.checked_mul(b)
                    .map(|v| div_round(v, SCALE, RoundingMode::HalfUp))
                    .ok_or(FormulaError::Overflow),
                Op::Div => {
                    if b == 0 { return Err(FormulaError::DivByZero); }
                    a.checked_mul(SCALE)
                        .map(|v| div_round(v, b, RoundingMode::HalfUp))
                        .ok_or(FormulaError::Overflow)
                }
            }
        }
        Expr::Call(name, args) => {
            let values: Result<Vec<i128>, _> =
                args.iter().map(|a| eval(a, vars, depth + 1)).collect();
            let values = values?;
            match (name.as_str(), values.len()) {
                ("MIN", 2) => Ok(values[0].min(values[1])),
                ("MAX", 2) => Ok(values[0].max(values[1])),
                ("ABS", 1) => Ok(values[0].abs()),
                ("ROUND", 1) => Ok(div_round(values[0], SCALE, RoundingMode::HalfUp) * SCALE),
                _ => Err(FormulaError::UnexpectedToken),
            }
        }
    }
}

/// Evaluate a formula such as `BASIC * 0.10` or
/// `min(OVERTIME_HOURS * HOURLY_RATE * 1.5, 500000)` to whole IQD.
/// Variable values are whole IQD (or plain counts such as hours).
pub fn evaluate(formula: &str, vars: &HashMap<String, i64>) -> Result<Iqd, FormulaError> {
    let tokens = tokenize(formula)?;
    if tokens.is_empty() {
        return Err(FormulaError::UnexpectedEnd);
    }
    let mut parser = Parser { tokens, pos: 0 };
    let expr = parser.expr(0)?;
    if parser.pos != parser.tokens.len() {
        return Err(FormulaError::UnexpectedToken);
    }
    let scaled = eval(&expr, vars, 0)?;
    let whole = div_round(scaled, SCALE, RoundingMode::HalfUp);
    i64::try_from(whole).map(Iqd).map_err(|_| FormulaError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn vars() -> HashMap<String, i64> {
        HashMap::from([
            ("BASIC".to_string(), 1_000_000),
            ("OVERTIME_HOURS".to_string(), 10),
            ("HOURLY_RATE".to_string(), 5_000),
        ])
    }
    #[test]
    fn percent_of_basic() {
        assert_eq!(evaluate("BASIC * 0.10", &vars()).unwrap(), Iqd(100_000));
    }
    #[test]
    fn overtime_formula() {
        assert_eq!(
            evaluate("OVERTIME_HOURS * HOURLY_RATE * 1.5", &vars()).unwrap(),
            Iqd(75_000)
        );
    }
    #[test]
    fn min_cap_and_precedence() {
        assert_eq!(evaluate("min(BASIC, 500000)", &vars()).unwrap(), Iqd(500_000));
        assert_eq!(evaluate("1000 + 2000 * 3", &vars()).unwrap(), Iqd(7_000));
        assert_eq!(evaluate("(1000 + 2000) * 3", &vars()).unwrap(), Iqd(9_000));
    }
    #[test]
    fn rejects_unsafe_or_unknown() {
        assert!(evaluate("BASIC; DROP TABLE employees", &vars()).is_err());
        assert!(evaluate("system(BASIC)", &vars()).is_err());
        assert!(evaluate("NOPE * 2", &vars()).is_err());
        assert!(evaluate("BASIC / 0", &vars()).is_err());
    }
}
