use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    LParen,
    RParen,
    LBracket,
    RBracket,
    Semi,
    SemiSemi,
    Comma,
    Plus,
    Mult,
    Lt,
    AndAnd,
    OrOr,
    Eq,
    Arrow,
    Cons,
    Bar,
    Colon,
    Dot,
    Caret,
    Let,
    Rec,
    In,
    Fun,
    DFun,
    If,
    Then,
    Else,
    True,
    False,
    AndKw,
    Match,
    With,
    TInt,
    TBool,
    TString,
    TList,
    PrintString,
    Proj1,
    Proj2,
    Int(i64),
    Ident(String),
    TyVar(String),
    String(String),
    Eof,
}

pub fn lex(input: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut pos = 0;

    while pos < chars.len() {
        let ch = chars[pos];
        match ch {
            ' ' | '\t' | '\r' | '\n' | '\u{000c}' => pos += 1,
            '(' if peek(&chars, pos + 1) == Some('*') => {
                pos += 2;
                skip_comment(&chars, &mut pos)?;
            }
            '(' => {
                tokens.push(Token::LParen);
                pos += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                pos += 1;
            }
            '[' => {
                tokens.push(Token::LBracket);
                pos += 1;
            }
            ']' => {
                tokens.push(Token::RBracket);
                pos += 1;
            }
            ';' if peek(&chars, pos + 1) == Some(';') => {
                tokens.push(Token::SemiSemi);
                pos += 2;
            }
            ';' => {
                tokens.push(Token::Semi);
                pos += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                pos += 1;
            }
            '+' => {
                tokens.push(Token::Plus);
                pos += 1;
            }
            '*' => {
                tokens.push(Token::Mult);
                pos += 1;
            }
            '<' => {
                tokens.push(Token::Lt);
                pos += 1;
            }
            '&' if peek(&chars, pos + 1) == Some('&') => {
                tokens.push(Token::AndAnd);
                pos += 2;
            }
            '|' if peek(&chars, pos + 1) == Some('|') => {
                tokens.push(Token::OrOr);
                pos += 2;
            }
            '|' => {
                tokens.push(Token::Bar);
                pos += 1;
            }
            '=' => {
                tokens.push(Token::Eq);
                pos += 1;
            }
            '-' if peek(&chars, pos + 1) == Some('>') => {
                tokens.push(Token::Arrow);
                pos += 2;
            }
            '-' if peek(&chars, pos + 1).is_some_and(|c| c.is_ascii_digit()) => {
                let (value, next) = read_int(&chars, pos)?;
                tokens.push(Token::Int(value));
                pos = next;
            }
            '-' => return Err(Error::new("unexpected '-'")),
            ':' if peek(&chars, pos + 1) == Some(':') => {
                tokens.push(Token::Cons);
                pos += 2;
            }
            ':' => {
                tokens.push(Token::Colon);
                pos += 1;
            }
            '.' => {
                tokens.push(Token::Dot);
                pos += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                pos += 1;
            }
            '"' => {
                let (value, next) = read_string(&chars, pos)?;
                tokens.push(Token::String(value));
                pos = next;
            }
            '\'' => {
                let (name, next) = read_tyvar(&chars, pos)?;
                tokens.push(Token::TyVar(name));
                pos = next;
            }
            ch if ch.is_ascii_digit() => {
                let (value, next) = read_int(&chars, pos)?;
                tokens.push(Token::Int(value));
                pos = next;
            }
            ch if is_ident_start(ch) => {
                let (ident, next) = read_ident(&chars, pos);
                tokens.push(keyword_or_ident(ident));
                pos = next;
            }
            _ => return Err(Error::new(format!("unexpected character '{}'", ch))),
        }
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}

fn skip_comment(chars: &[char], pos: &mut usize) -> Result<()> {
    let mut depth = 1;
    while *pos < chars.len() {
        if chars[*pos] == '(' && peek(chars, *pos + 1) == Some('*') {
            depth += 1;
            *pos += 2;
        } else if chars[*pos] == '*' && peek(chars, *pos + 1) == Some(')') {
            depth -= 1;
            *pos += 2;
            if depth == 0 {
                return Ok(());
            }
        } else {
            *pos += 1;
        }
    }
    Err(Error::new("unterminated comment"))
}

fn read_int(chars: &[char], pos: usize) -> Result<(i64, usize)> {
    let mut end = pos;
    if chars[end] == '-' {
        end += 1;
    }
    while end < chars.len() && chars[end].is_ascii_digit() {
        end += 1;
    }
    let text: String = chars[pos..end].iter().collect();
    let value = text
        .parse::<i64>()
        .map_err(|_| Error::new(format!("invalid integer literal '{}'", text)))?;
    Ok((value, end))
}

fn read_string(chars: &[char], pos: usize) -> Result<(String, usize)> {
    let mut end = pos + 1;
    let mut value = String::new();
    while end < chars.len() {
        match chars[end] {
            '"' => return Ok((value, end + 1)),
            '\\' if end + 1 < chars.len() => {
                end += 1;
                let escaped = match chars[end] {
                    'n' => '\n',
                    't' => '\t',
                    '"' => '"',
                    '\\' => '\\',
                    other => other,
                };
                value.push(escaped);
                end += 1;
            }
            ch => {
                value.push(ch);
                end += 1;
            }
        }
    }
    Err(Error::new("unterminated string literal"))
}

fn read_tyvar(chars: &[char], pos: usize) -> Result<(String, usize)> {
    let mut end = pos + 1;
    if end >= chars.len() || !is_ident_start(chars[end]) {
        return Err(Error::new("invalid type variable"));
    }
    while end < chars.len() && is_ident_continue(chars[end]) {
        end += 1;
    }
    Ok((chars[pos..end].iter().collect(), end))
}

fn read_ident(chars: &[char], pos: usize) -> (String, usize) {
    let mut end = pos + 1;
    while end < chars.len() && (is_ident_continue(chars[end]) || chars[end] == '\'') {
        end += 1;
    }
    (chars[pos..end].iter().collect(), end)
}

fn keyword_or_ident(ident: String) -> Token {
    match ident.as_str() {
        "let" => Token::Let,
        "rec" => Token::Rec,
        "in" => Token::In,
        "fun" => Token::Fun,
        "dfun" => Token::DFun,
        "if" => Token::If,
        "then" => Token::Then,
        "else" => Token::Else,
        "true" => Token::True,
        "false" => Token::False,
        "and" => Token::AndKw,
        "match" => Token::Match,
        "with" => Token::With,
        "int" => Token::TInt,
        "bool" => Token::TBool,
        "string" => Token::TString,
        "list" => Token::TList,
        "print_string" => Token::PrintString,
        "proj1" => Token::Proj1,
        "proj2" => Token::Proj2,
        _ => Token::Ident(ident),
    }
}

fn peek(chars: &[char], pos: usize) -> Option<char> {
    chars.get(pos).copied()
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_lowercase() || ch.is_ascii_uppercase() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_lowercase() || ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_'
}
