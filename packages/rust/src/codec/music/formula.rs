//! The formulas of `devices/music/tables.yaml`: whole numbers, names, four
//! operators, the comparisons and four functions. The header of that file
//! gives the grammar.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// One formula, parsed. Its text is kept for the error messages and for
/// [`Serialize`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formula {
    text: String,
    tree: Node,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Int(i64),
    Name(String),
    Binary(Op, Box<Node>, Box<Node>),
    Call(Func, Vec<Node>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Func {
    If,
    Ceil,
    Max,
    Min,
}

impl Func {
    fn named(name: &str) -> Option<(Self, usize)> {
        Some(match name {
            "if" => (Self::If, 3),
            "ceil" => (Self::Ceil, 2),
            "max" => (Self::Max, 2),
            "min" => (Self::Min, 2),
            _ => return None,
        })
    }
}

impl Formula {
    /// Read `text`.
    ///
    /// # Errors
    ///
    /// The reason, for the caller to wrap: an unknown character or function,
    /// a wrong argument count, or a formula that ends too soon.
    pub fn parse(text: &str) -> Result<Self, String> {
        let tokens = tokens(text)?;
        let mut parser = Parser { tokens, at: 0 };
        let tree = parser.comparison()?;
        if let Some(extra) = parser.tokens.get(parser.at) {
            return Err(format!("`{text}`: unexpected `{extra}`"));
        }
        Ok(Self {
            text: text.to_owned(),
            tree,
        })
    }

    /// The text that the device file wrote.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The name alone, where the formula is only a name.
    #[must_use]
    pub fn bare_name(&self) -> Option<&str> {
        match &self.tree {
            Node::Name(name) => Some(name),
            _ => None,
        }
    }

    /// Every name that the formula reads.
    #[must_use]
    pub fn names(&self) -> Vec<&str> {
        let mut found = Vec::new();
        collect(&self.tree, &mut found);
        found
    }

    /// `value` gives each name. A comparison gives 1 or 0, and `if` takes any
    /// value other than 0 as true.
    ///
    /// # Errors
    ///
    /// The reason, for a name that `value` does not know, a division by zero
    /// or an overflow.
    pub fn eval(&self, value: &dyn Fn(&str) -> Option<i64>) -> Result<i64, String> {
        eval(&self.tree, value).map_err(|reason| format!("`{}`: {reason}", self.text))
    }
}

fn collect<'a>(node: &'a Node, found: &mut Vec<&'a str>) {
    match node {
        Node::Int(_) => {}
        Node::Name(name) => found.push(name),
        Node::Binary(_, left, right) => {
            collect(left, found);
            collect(right, found);
        }
        Node::Call(_, args) => args.iter().for_each(|arg| collect(arg, found)),
    }
}

fn eval(node: &Node, value: &dyn Fn(&str) -> Option<i64>) -> Result<i64, String> {
    let overflow = || "the result overflows".to_owned();
    Ok(match node {
        Node::Int(int) => *int,
        Node::Name(name) => value(name).ok_or_else(|| format!("no value for `{name}`"))?,
        Node::Binary(op, left, right) => {
            let (a, b) = (eval(left, value)?, eval(right, value)?);
            match op {
                Op::Add => a.checked_add(b).ok_or_else(overflow)?,
                Op::Sub => a.checked_sub(b).ok_or_else(overflow)?,
                Op::Mul => a.checked_mul(b).ok_or_else(overflow)?,
                Op::Div => divide(a, b)?.0,
                Op::Lt => i64::from(a < b),
                Op::Le => i64::from(a <= b),
                Op::Gt => i64::from(a > b),
                Op::Ge => i64::from(a >= b),
                Op::Eq => i64::from(a == b),
            }
        }
        Node::Call(Func::If, args) => match args.as_slice() {
            [test, then, _] if eval(test, value)? != 0 => eval(then, value)?,
            [_, _, other] => eval(other, value)?,
            _ => return Err("`if` takes three arguments".to_owned()),
        },
        Node::Call(func, args) => {
            let [a, b] = args.as_slice() else {
                return Err("the function takes two arguments".to_owned());
            };
            let (a, b) = (eval(a, value)?, eval(b, value)?);
            match func {
                Func::Ceil => {
                    let (quotient, remainder) = divide(a, b)?;
                    if remainder == 0 {
                        quotient
                    } else {
                        quotient + 1
                    }
                }
                Func::Max => a.max(b),
                Func::Min => a.min(b),
                Func::If => return Err("`if` takes three arguments".to_owned()),
            }
        }
    })
}

/// The quotient rounded down, and the remainder that goes with it.
fn divide(a: i64, b: i64) -> Result<(i64, i64), String> {
    let quotient = a
        .checked_div_euclid(b)
        .ok_or_else(|| "division by zero or overflow".to_owned())?;
    Ok((quotient, a.rem_euclid(b)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Int(i64),
    Name(String),
    Symbol(&'static str),
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(int) => write!(f, "{int}"),
            Self::Name(name) => f.write_str(name),
            Self::Symbol(symbol) => f.write_str(symbol),
        }
    }
}

const SYMBOLS: [&str; 12] = [
    "<=", ">=", "==", "<", ">", "+", "-", "*", "/", "(", ")", ",",
];

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut found = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        if let Some(symbol) = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol)) {
            found.push(Token::Symbol(symbol));
            rest = &rest[symbol.len()..];
        } else if first.is_ascii_alphanumeric() || first == '_' {
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            let word = &rest[..end];
            found.push(if first.is_ascii_digit() {
                Token::Int(int(word).ok_or_else(|| format!("`{text}`: `{word}` is not a number"))?)
            } else {
                Token::Name(word.to_owned())
            });
            rest = &rest[end..];
        } else {
            return Err(format!("`{text}`: unexpected `{first}`"));
        }
        rest = rest.trim_start();
    }
    Ok(found)
}

fn int(word: &str) -> Option<i64> {
    match word.strip_prefix("0x") {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => word.parse().ok(),
    }
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek_symbol(&self) -> Option<&'static str> {
        match self.tokens.get(self.at) {
            Some(Token::Symbol(symbol)) => Some(symbol),
            _ => None,
        }
    }

    fn expect(&mut self, symbol: &str) -> Result<(), String> {
        if self.peek_symbol() == Some(symbol) {
            self.at += 1;
            Ok(())
        } else {
            Err(format!("`{symbol}` is missing"))
        }
    }

    fn comparison(&mut self) -> Result<Node, String> {
        let left = self.sum()?;
        let op = match self.peek_symbol() {
            Some("<") => Op::Lt,
            Some("<=") => Op::Le,
            Some(">") => Op::Gt,
            Some(">=") => Op::Ge,
            Some("==") => Op::Eq,
            _ => return Ok(left),
        };
        self.at += 1;
        Ok(Node::Binary(op, Box::new(left), Box::new(self.sum()?)))
    }

    fn sum(&mut self) -> Result<Node, String> {
        let mut left = self.term()?;
        while let Some(op) = match self.peek_symbol() {
            Some("+") => Some(Op::Add),
            Some("-") => Some(Op::Sub),
            _ => None,
        } {
            self.at += 1;
            left = Node::Binary(op, Box::new(left), Box::new(self.term()?));
        }
        Ok(left)
    }

    fn term(&mut self) -> Result<Node, String> {
        let mut left = self.atom()?;
        while let Some(op) = match self.peek_symbol() {
            Some("*") => Some(Op::Mul),
            Some("/") => Some(Op::Div),
            _ => None,
        } {
            self.at += 1;
            left = Node::Binary(op, Box::new(left), Box::new(self.atom()?));
        }
        Ok(left)
    }

    fn atom(&mut self) -> Result<Node, String> {
        let token = self
            .tokens
            .get(self.at)
            .cloned()
            .ok_or_else(|| "the formula ends too soon".to_owned())?;
        self.at += 1;
        match token {
            Token::Int(int) => Ok(Node::Int(int)),
            Token::Symbol("(") => {
                let inner = self.comparison()?;
                self.expect(")")?;
                Ok(inner)
            }
            Token::Symbol("-") => Ok(Node::Binary(
                Op::Sub,
                Box::new(Node::Int(0)),
                Box::new(self.atom()?),
            )),
            Token::Name(name) if self.peek_symbol() == Some("(") => {
                let (func, arity) =
                    Func::named(&name).ok_or_else(|| format!("no function `{name}`"))?;
                self.at += 1;
                let mut args = vec![self.comparison()?];
                while self.peek_symbol() == Some(",") {
                    self.at += 1;
                    args.push(self.comparison()?);
                }
                self.expect(")")?;
                if args.len() != arity {
                    return Err(format!("`{name}` takes {arity} arguments"));
                }
                Ok(Node::Call(func, args))
            }
            Token::Name(name) => Ok(Node::Name(name)),
            Token::Symbol(symbol) => Err(format!("unexpected `{symbol}`")),
        }
    }
}

/// A formula in YAML: a string, or a whole number.
impl<'de> Deserialize<'de> for Formula {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Int(i64),
            Text(String),
        }
        let text = match Raw::deserialize(deserializer)? {
            Raw::Int(int) => int.to_string(),
            Raw::Text(text) => text,
        };
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

impl Serialize for Formula {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text)
    }
}
