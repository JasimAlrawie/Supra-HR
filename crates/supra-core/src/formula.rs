use std::collections::BTreeMap;

use crate::error::CoreError;

const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Number(i128), // scaled integer representing value * SCALE when decimal literal is parsed
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Comma,
}

/// Fixed-point scale for formula intermediates (4 decimal places = basis points).
/// Final results are rounded back to whole IQD integers (`i64`).
const SCALE: i128 = 10_000;

/// Evaluates a safe, sandboxed arithmetic payroll formula into a whole `i64` IQD amount.
///
/// Supported syntax:
/// - Integer & decimal literals (e.g., `150000`, `1.5`, `0.10`)
/// - Uppercase/lowercase variable identifiers (`BASIC`, `OVERTIME_MINUTES`, `HOURLY_RATE`)
/// - Binary operators: `+`, `-`, `*`, `/`
/// - Unary `-` and `+`
/// - Parentheses `(...)`
/// - Functions: `min(a, b)`, `max(a, b)`, `round(x)`
///
/// Zero dynamic code execution, zero recursion bombs (depth capped at 32).
pub fn eval_formula(expr: &str, vars: &BTreeMap<String, i64>) -> Result<i64, CoreError> {
    let tokens = tokenize(expr)?;
    if tokens.is_empty() {
        return Err(CoreError::FormulaSyntax("empty expression".into()));
    }
    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        vars,
        depth: 0,
    };
    let scaled_val = parser.parse_expr()?;
    if parser.pos < parser.tokens.len() {
        return Err(CoreError::FormulaSyntax(format!(
            "unexpected token at position {}",
            parser.pos
        )));
    }
    // Round back from SCALE to whole integer (half away from zero)
    let rounded = div_round_half_up(scaled_val, SCALE)?;
    i64::try_from(rounded).map_err(|_| CoreError::Overflow {
        context: "formula result overflows i64",
    })
}

fn tokenize(input: &str) -> Result<Vec<Token>, CoreError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        match ch {
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                i += 1;
            }
            '/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                i += 1;
            }
            c if c.is_ascii_digit() => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().collect();
                let scaled = parse_decimal_scaled(&raw)?;
                tokens.push(Token::Number(scaled));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let name: String = chars[start..i].iter().collect();
                tokens.push(Token::Ident(name));
            }
            other => {
                return Err(CoreError::FormulaSyntax(format!(
                    "unexpected character '{other}'"
                )));
            }
        }
    }
    Ok(tokens)
}

fn parse_decimal_scaled(raw: &str) -> Result<i128, CoreError> {
    let mut parts = raw.split('.');
    let int_part = parts.next().unwrap_or("0");
    let frac_part = parts.next();
    if parts.next().is_some() {
        return Err(CoreError::FormulaSyntax(format!("invalid number '{raw}'")));
    }
    let whole: i128 = int_part
        .parse()
        .map_err(|_| CoreError::FormulaSyntax(format!("invalid integer '{raw}'")))?;
    let mut scaled = whole
        .checked_mul(SCALE)
        .ok_or(CoreError::Overflow { context: "literal" })?;
    if let Some(frac) = frac_part {
        let mut frac_val: i128 = 0;
        let mut factor: i128 = SCALE / 10;
        for ch in frac.chars().take(4) {
            let d = ch
                .to_digit(10)
                .ok_or_else(|| CoreError::FormulaSyntax(format!("invalid digit in '{raw}'")))?;
            frac_val += i128::from(d) * factor;
            factor /= 10;
        }
        scaled = scaled.checked_add(frac_val).ok_or(CoreError::Overflow {
            context: "fraction",
        })?;
    }
    Ok(scaled)
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    vars: &'a BTreeMap<String, i64>,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn bump(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn enter_depth(&mut self) -> Result<(), CoreError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(CoreError::FormulaEval(
                "nesting depth limit exceeded".into(),
            ));
        }
        Ok(())
    }

    fn exit_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn parse_expr(&mut self) -> Result<i128, CoreError> {
        self.enter_depth()?;
        let mut left = self.parse_term()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Plus => {
                    self.bump();
                    let right = self.parse_term()?;
                    left = left.checked_add(right).ok_or(CoreError::Overflow {
                        context: "formula add",
                    })?;
                }
                Token::Minus => {
                    self.bump();
                    let right = self.parse_term()?;
                    left = left.checked_sub(right).ok_or(CoreError::Overflow {
                        context: "formula sub",
                    })?;
                }
                _ => break,
            }
        }
        self.exit_depth();
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<i128, CoreError> {
        let mut left = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Star => {
                    self.bump();
                    let right = self.parse_unary()?;
                    let prod = left.checked_mul(right).ok_or(CoreError::Overflow {
                        context: "formula mul",
                    })?;
                    left = div_round_half_up(prod, SCALE)?;
                }
                Token::Slash => {
                    self.bump();
                    let right = self.parse_unary()?;
                    if right == 0 {
                        return Err(CoreError::DivisionByZero {
                            context: "formula div",
                        });
                    }
                    let num = left.checked_mul(SCALE).ok_or(CoreError::Overflow {
                        context: "formula div scale",
                    })?;
                    left = div_round_half_up(num, right)?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<i128, CoreError> {
        match self.peek() {
            Some(Token::Plus) => {
                self.bump();
                self.parse_unary()
            }
            Some(Token::Minus) => {
                self.bump();
                let val = self.parse_unary()?;
                val.checked_neg().ok_or(CoreError::Overflow {
                    context: "formula negate",
                })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<i128, CoreError> {
        match self.bump() {
            Some(Token::Number(n)) => Ok(n),
            Some(Token::LParen) => {
                let inner = self.parse_expr()?;
                match self.bump() {
                    Some(Token::RParen) => Ok(inner),
                    _ => Err(CoreError::FormulaSyntax("expected ')'".into())),
                }
            }
            Some(Token::Ident(name)) => {
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.parse_call(&name)
                } else {
                    let v = self
                        .vars
                        .get(&name)
                        .or_else(|| self.vars.get(&name.to_ascii_uppercase()))
                        .copied()
                        .ok_or_else(|| {
                            CoreError::FormulaEval(format!("unknown variable '{name}'"))
                        })?;
                    i128::from(v).checked_mul(SCALE).ok_or(CoreError::Overflow {
                        context: "variable scale",
                    })
                }
            }
            other => Err(CoreError::FormulaSyntax(format!(
                "unexpected token {other:?}"
            ))),
        }
    }

    fn parse_call(&mut self, name: &str) -> Result<i128, CoreError> {
        // Consume '('
        self.bump();
        let mut args = Vec::new();
        if !matches!(self.peek(), Some(Token::RParen)) {
            loop {
                args.push(self.parse_expr()?);
                match self.peek() {
                    Some(Token::Comma) => {
                        self.bump();
                    }
                    Some(Token::RParen) => break,
                    _ => return Err(CoreError::FormulaSyntax("expected ',' or ')'".into())),
                }
            }
        }
        // Consume ')'
        self.bump();

        match name.to_ascii_lowercase().as_str() {
            "min" if args.len() == 2 => Ok(args[0].min(args[1])),
            "max" if args.len() == 2 => Ok(args[0].max(args[1])),
            "round" if args.len() == 1 => {
                let whole = div_round_half_up(args[0], SCALE)?;
                whole.checked_mul(SCALE).ok_or(CoreError::Overflow {
                    context: "round rescale",
                })
            }
            _ => Err(CoreError::FormulaEval(format!(
                "unsupported function '{name}' with {} arg(s)",
                args.len()
            ))),
        }
    }
}

fn div_round_half_up(numerator: i128, denominator: i128) -> Result<i128, CoreError> {
    if denominator == 0 {
        return Err(CoreError::DivisionByZero {
            context: "formula div_round",
        });
    }
    let sign = if (numerator < 0) ^ (denominator < 0) {
        -1_i128
    } else {
        1_i128
    };
    let n = numerator.unsigned_abs();
    let d = denominator.unsigned_abs();
    let q = n / d;
    let r = n % d;
    let rounded = if r > d / 2 || (d % 2 == 0 && r == d / 2) {
        q + 1
    } else {
        q
    };
    let signed = i128::try_from(rounded).map_err(|_| CoreError::Overflow {
        context: "formula rounding magnitude",
    })?;
    Ok(signed * sign)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_payroll_formulas() {
        let mut vars = BTreeMap::new();
        vars.insert("BASIC".to_string(), 1_000_000);
        vars.insert("OVERTIME_HOURS".to_string(), 10);
        vars.insert("HOURLY_RATE".to_string(), 5_000);

        assert_eq!(eval_formula("BASIC * 0.10", &vars).unwrap(), 100_000);
        assert_eq!(
            eval_formula("OVERTIME_HOURS * HOURLY_RATE * 1.5", &vars).unwrap(),
            75_000
        );
        assert_eq!(
            eval_formula("min(BASIC * 0.15, 120000)", &vars).unwrap(),
            120_000
        );
        assert_eq!(eval_formula("max(0, BASIC - 1200000)", &vars).unwrap(), 0);
    }

    #[test]
    fn rejects_invalid_and_unsafe_expressions() {
        let vars = BTreeMap::new();
        assert!(eval_formula("", &vars).is_err());
        assert!(eval_formula("10 / 0", &vars).is_err());
        assert!(eval_formula("UNKNOWN + 1", &vars).is_err());
        assert!(eval_formula("exec(1)", &vars).is_err());
    }
}
