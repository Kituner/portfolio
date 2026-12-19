use std::collections::BTreeMap;

use crate::ast::{BinOp, Binding, BoolOp, DeclGroup, Expr, Pattern, RecBinding, TopLevel};
use crate::lexer::{Token, lex};
use crate::types::Type;
use crate::{Error, Result};

pub fn parse_programs(input: &str) -> Result<Vec<TopLevel>> {
    let tokens = lex(input)?;
    Parser::new(tokens).parse_programs()
}

pub fn parse_type_text(input: &str) -> Result<Type> {
    let tokens = lex(input)?;
    let mut parser = Parser::new(tokens);
    let mut names = BTreeMap::new();
    let ty = parser.parse_type_with_names(&mut names)?;
    parser.expect_eof()?;
    Ok(ty)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    next_tyvar: u32,
}

#[derive(Debug)]
enum Param {
    Plain(String),
    Typed(String, Type),
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            next_tyvar: 0,
        }
    }

    fn parse_programs(&mut self) -> Result<Vec<TopLevel>> {
        let mut programs = Vec::new();
        while !self.at_eof() {
            programs.push(self.parse_toplevel()?);
        }
        Ok(programs)
    }

    fn parse_toplevel(&mut self) -> Result<TopLevel> {
        if matches!(self.current(), Token::Let) {
            let saved = self.pos;
            self.pos += 1;
            if let Ok(groups) = self.parse_toplevel_decl_groups_after_let() {
                if self.consume(|t| matches!(t, Token::SemiSemi)) {
                    return Ok(TopLevel::DeclGroups(groups));
                }
            }
            self.pos = saved;
        }

        let expr = self.parse_expr()?;
        self.expect_semi_semi()?;
        Ok(TopLevel::Expr(expr))
    }

    fn parse_toplevel_decl_groups_after_let(&mut self) -> Result<Vec<DeclGroup>> {
        let mut groups = Vec::new();
        groups.push(self.parse_decl_group_after_let()?);
        while self.consume_let() {
            groups.push(self.parse_decl_group_after_let()?);
        }
        Ok(groups)
    }

    fn parse_decl_group_after_let(&mut self) -> Result<DeclGroup> {
        if self.consume_rec() {
            let mut bindings = vec![self.parse_rec_binding()?];
            while self.consume_and_kw() {
                bindings.push(self.parse_rec_binding()?);
            }
            Ok(DeclGroup::LetRec(bindings))
        } else {
            let mut bindings = vec![self.parse_binding()?];
            while self.consume_and_kw() {
                bindings.push(self.parse_binding()?);
            }
            Ok(DeclGroup::Let(bindings))
        }
    }

    fn parse_binding(&mut self) -> Result<Binding> {
        let name = self.expect_ident()?;
        let params = self.parse_ident_params_until_eq()?;
        self.expect_eq()?;
        let expr = self.parse_expr()?;
        let expr = if params.is_empty() {
            expr
        } else {
            Expr::fun_many(params, expr)
        };
        Ok(Binding { name, expr })
    }

    fn parse_rec_binding(&mut self) -> Result<RecBinding> {
        let name = self.expect_ident()?;
        let params = self.parse_ident_params_until_eq()?;
        self.expect_eq()?;
        let expr = self.parse_expr()?;
        let expr = if params.is_empty() {
            expr
        } else {
            Expr::fun_many(params, expr)
        };
        Ok(RecBinding { name, expr })
    }

    fn parse_ident_params_until_eq(&mut self) -> Result<Vec<String>> {
        let mut params = Vec::new();
        while matches!(self.current(), Token::Ident(_)) {
            params.push(self.expect_ident()?);
        }
        Ok(params)
    }

    fn parse_expr(&mut self) -> Result<Expr> {
        match self.current() {
            Token::If => self.parse_if_expr(),
            Token::Let => self.parse_let_expr(),
            Token::Fun | Token::DFun => self.parse_fun_expr(),
            Token::Match => self.parse_match_expr(),
            _ => self.parse_cons_expr(),
        }
    }

    fn parse_if_expr(&mut self) -> Result<Expr> {
        self.expect_if()?;
        let cond = self.parse_expr()?;
        self.expect_then()?;
        let then_expr = self.parse_expr()?;
        self.expect_else()?;
        let else_expr = self.parse_expr()?;
        Ok(Expr::If(
            Box::new(cond),
            Box::new(then_expr),
            Box::new(else_expr),
        ))
    }

    fn parse_let_expr(&mut self) -> Result<Expr> {
        self.expect_let()?;
        if self.consume_rec() {
            let mut bindings = vec![self.parse_rec_binding()?];
            while self.consume_and_kw() {
                bindings.push(self.parse_rec_binding()?);
            }
            self.expect_in()?;
            let body = self.parse_expr()?;
            Ok(Expr::LetRec(bindings, Box::new(body)))
        } else {
            let mut bindings = vec![self.parse_binding()?];
            while self.consume_and_kw() {
                bindings.push(self.parse_binding()?);
            }
            self.expect_in()?;
            let body = self.parse_expr()?;
            Ok(Expr::Let(bindings, Box::new(body)))
        }
    }

    fn parse_fun_expr(&mut self) -> Result<Expr> {
        let dynamic = self.consume_dfun();
        if !dynamic {
            self.expect_fun()?;
        }
        let mut params = Vec::new();
        loop {
            match self.current() {
                Token::Ident(_) => params.push(Param::Plain(self.expect_ident()?)),
                Token::LParen => {
                    let saved = self.pos;
                    self.pos += 1;
                    if let Token::Ident(_) = self.current() {
                        let name = self.expect_ident()?;
                        if self.consume_colon() {
                            let mut names = BTreeMap::new();
                            let ty = self.parse_type_with_names(&mut names)?;
                            self.expect_rparen()?;
                            params.push(Param::Typed(name, ty));
                        } else {
                            self.pos = saved;
                            break;
                        }
                    } else {
                        self.pos = saved;
                        break;
                    }
                }
                _ => break,
            }
        }
        if params.is_empty() {
            return Err(Error::new("function requires at least one parameter"));
        }
        self.expect_arrow()?;
        let body = self.parse_expr()?;
        let mut expr = body;
        for param in params.into_iter().rev() {
            expr = match (dynamic, param) {
                (false, Param::Plain(name)) => Expr::Fun(name, Box::new(expr)),
                (true, Param::Plain(name)) => Expr::DynFun(name, Box::new(expr)),
                (false, Param::Typed(name, ty)) => Expr::FunAnnot(name, ty, Box::new(expr)),
                (true, Param::Typed(_, _)) => {
                    return Err(Error::new("typed dfun parameters are not supported"));
                }
            };
        }
        Ok(expr)
    }

    fn parse_match_expr(&mut self) -> Result<Expr> {
        self.expect_match()?;
        let scrutinee = self.parse_expr()?;
        self.expect_with()?;
        self.consume_bar();
        let mut arms = Vec::new();
        loop {
            let pattern = self.parse_pattern()?;
            self.expect_arrow()?;
            let expr = self.parse_expr()?;
            arms.push((pattern, expr));
            if !self.consume_bar() {
                break;
            }
        }
        Ok(Expr::Match(Box::new(scrutinee), arms))
    }

    fn parse_cons_expr(&mut self) -> Result<Expr> {
        let left = self.parse_or_expr()?;
        if self.consume_cons() {
            let right = self.parse_expr()?;
            Ok(Expr::Cons(Box::new(left), Box::new(right)))
        } else {
            Ok(left)
        }
    }

    fn parse_or_expr(&mut self) -> Result<Expr> {
        let mut expr = self.parse_and_expr()?;
        while self.consume_or_or() {
            let rhs = self.parse_and_expr()?;
            expr = Expr::BoolOp(BoolOp::Or, Box::new(expr), Box::new(rhs));
        }
        Ok(expr)
    }

    fn parse_and_expr(&mut self) -> Result<Expr> {
        let mut expr = self.parse_lt_expr()?;
        while self.consume_and_and() {
            let rhs = self.parse_lt_expr()?;
            expr = Expr::BoolOp(BoolOp::And, Box::new(expr), Box::new(rhs));
        }
        Ok(expr)
    }

    fn parse_lt_expr(&mut self) -> Result<Expr> {
        let mut expr = self.parse_plus_expr()?;
        while self.consume_lt() {
            let rhs = self.parse_plus_expr()?;
            expr = Expr::BinOp(BinOp::Lt, Box::new(expr), Box::new(rhs));
        }
        Ok(expr)
    }

    fn parse_plus_expr(&mut self) -> Result<Expr> {
        let mut expr = self.parse_mult_expr()?;
        loop {
            if self.consume_plus() {
                let rhs = self.parse_mult_expr()?;
                expr = Expr::BinOp(BinOp::Plus, Box::new(expr), Box::new(rhs));
            } else if self.consume_caret() {
                let rhs = self.parse_mult_expr()?;
                expr = Expr::StrConcat(Box::new(expr), Box::new(rhs));
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_mult_expr(&mut self) -> Result<Expr> {
        let mut expr = self.parse_app_expr()?;
        while self.consume_mult() {
            let rhs = self.parse_app_expr()?;
            expr = Expr::BinOp(BinOp::Mult, Box::new(expr), Box::new(rhs));
        }
        Ok(expr)
    }

    fn parse_app_expr(&mut self) -> Result<Expr> {
        let mut expr = self.parse_postfix_expr()?;
        while self.can_start_application_arg() {
            let arg = self.parse_postfix_expr()?;
            expr = Expr::App(Box::new(expr), Box::new(arg));
        }
        Ok(expr)
    }

    fn parse_postfix_expr(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary_expr()?;
        loop {
            if self.consume_dot() {
                self.expect_lbracket()?;
                let index = self.parse_expr()?;
                self.expect_rbracket()?;
                expr = Expr::StrNth(Box::new(expr), Box::new(index));
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary_expr(&mut self) -> Result<Expr> {
        match self.current().clone() {
            Token::Int(value) => {
                self.pos += 1;
                Ok(Expr::Int(value))
            }
            Token::True => {
                self.pos += 1;
                Ok(Expr::Bool(true))
            }
            Token::False => {
                self.pos += 1;
                Ok(Expr::Bool(false))
            }
            Token::String(value) => {
                self.pos += 1;
                Ok(Expr::String(value))
            }
            Token::Ident(name) => {
                self.pos += 1;
                Ok(Expr::Var(name))
            }
            Token::If => self.parse_if_expr(),
            Token::Let => self.parse_let_expr(),
            Token::Fun | Token::DFun => self.parse_fun_expr(),
            Token::Match => self.parse_match_expr(),
            Token::PrintString => {
                self.pos += 1;
                let expr = self.parse_expr()?;
                Ok(Expr::PrintString(Box::new(expr)))
            }
            Token::Proj1 => {
                self.pos += 1;
                let expr = self.parse_primary_expr()?;
                Ok(Expr::Proj1(Box::new(expr)))
            }
            Token::Proj2 => {
                self.pos += 1;
                let expr = self.parse_primary_expr()?;
                Ok(Expr::Proj2(Box::new(expr)))
            }
            Token::LBracket => self.parse_list_expr(),
            Token::LParen => self.parse_parenthesized_expr(),
            other => Err(Error::new(format!(
                "expected expression, found {:?}",
                other
            ))),
        }
    }

    fn parse_list_expr(&mut self) -> Result<Expr> {
        self.expect_lbracket()?;
        if self.consume_rbracket() {
            return Ok(Expr::Nil);
        }
        let mut elems = Vec::new();
        elems.push(self.parse_expr()?);
        while self.consume_semi() {
            elems.push(self.parse_expr()?);
        }
        self.expect_rbracket()?;
        Ok(elems.into_iter().rev().fold(Expr::Nil, |tail, head| {
            Expr::Cons(Box::new(head), Box::new(tail))
        }))
    }

    fn parse_parenthesized_expr(&mut self) -> Result<Expr> {
        self.expect_lparen()?;
        if self.consume_plus() {
            self.expect_rparen()?;
            return Ok(make_binop_fun(BinOp::Plus));
        }
        if self.consume_mult() {
            self.expect_rparen()?;
            return Ok(make_binop_fun(BinOp::Mult));
        }
        if self.consume_lt() {
            self.expect_rparen()?;
            return Ok(make_binop_fun(BinOp::Lt));
        }
        if self.consume_and_and() {
            self.expect_rparen()?;
            return Ok(make_boolop_fun(BoolOp::And));
        }
        if self.consume_or_or() {
            self.expect_rparen()?;
            return Ok(make_boolop_fun(BoolOp::Or));
        }

        let expr = self.parse_expr()?;
        if self.consume_comma() {
            let right = self.parse_expr()?;
            self.expect_rparen()?;
            Ok(Expr::Pair(Box::new(expr), Box::new(right)))
        } else if self.consume_colon() {
            let mut names = BTreeMap::new();
            let ty = self.parse_type_with_names(&mut names)?;
            self.expect_rparen()?;
            Ok(Expr::Annot(Box::new(expr), ty))
        } else {
            self.expect_rparen()?;
            Ok(expr)
        }
    }

    fn parse_pattern(&mut self) -> Result<Pattern> {
        let left = self.parse_pattern_atom()?;
        if self.consume_cons() {
            let right = self.parse_pattern()?;
            Ok(Pattern::Cons(Box::new(left), Box::new(right)))
        } else {
            Ok(left)
        }
    }

    fn parse_pattern_atom(&mut self) -> Result<Pattern> {
        match self.current().clone() {
            Token::Ident(name) => {
                self.pos += 1;
                Ok(Pattern::Var(name))
            }
            Token::Int(value) => {
                self.pos += 1;
                Ok(Pattern::Int(value))
            }
            Token::True => {
                self.pos += 1;
                Ok(Pattern::Bool(true))
            }
            Token::False => {
                self.pos += 1;
                Ok(Pattern::Bool(false))
            }
            Token::LBracket => self.parse_list_pattern(),
            Token::LParen => {
                self.expect_lparen()?;
                let pattern = self.parse_pattern()?;
                self.expect_rparen()?;
                Ok(pattern)
            }
            other => Err(Error::new(format!("expected pattern, found {:?}", other))),
        }
    }

    fn parse_list_pattern(&mut self) -> Result<Pattern> {
        self.expect_lbracket()?;
        if self.consume_rbracket() {
            return Ok(Pattern::Nil);
        }
        let mut elems = Vec::new();
        elems.push(self.parse_pattern()?);
        while self.consume_semi() {
            elems.push(self.parse_pattern()?);
        }
        self.expect_rbracket()?;
        Ok(elems.into_iter().rev().fold(Pattern::Nil, |tail, head| {
            Pattern::Cons(Box::new(head), Box::new(tail))
        }))
    }

    fn parse_type_with_names(&mut self, names: &mut BTreeMap<String, u32>) -> Result<Type> {
        self.parse_type_fun(names)
    }

    fn parse_type_fun(&mut self, names: &mut BTreeMap<String, u32>) -> Result<Type> {
        let left = self.parse_type_list(names)?;
        if self.consume_arrow() {
            let right = self.parse_type_fun(names)?;
            Ok(Type::fun(left, right))
        } else {
            Ok(left)
        }
    }

    fn parse_type_list(&mut self, names: &mut BTreeMap<String, u32>) -> Result<Type> {
        let mut ty = self.parse_type_atom(names)?;
        while self.consume_tlist() {
            ty = Type::list(ty);
        }
        Ok(ty)
    }

    fn parse_type_atom(&mut self, names: &mut BTreeMap<String, u32>) -> Result<Type> {
        match self.current().clone() {
            Token::TInt => {
                self.pos += 1;
                Ok(Type::Int)
            }
            Token::TBool => {
                self.pos += 1;
                Ok(Type::Bool)
            }
            Token::TString => {
                self.pos += 1;
                Ok(Type::Str)
            }
            Token::TyVar(name) => {
                self.pos += 1;
                let id = if let Some(id) = names.get(&name) {
                    *id
                } else {
                    let id = self.next_tyvar;
                    self.next_tyvar += 1;
                    names.insert(name, id);
                    id
                };
                Ok(Type::Var(id))
            }
            Token::LParen => {
                self.expect_lparen()?;
                let left = self.parse_type_with_names(names)?;
                if self.consume_comma() {
                    let right = self.parse_type_with_names(names)?;
                    self.expect_rparen()?;
                    Ok(Type::pair(left, right))
                } else {
                    self.expect_rparen()?;
                    Ok(left)
                }
            }
            other => Err(Error::new(format!("expected type, found {:?}", other))),
        }
    }

    fn can_start_application_arg(&self) -> bool {
        matches!(
            self.current(),
            Token::Int(_)
                | Token::True
                | Token::False
                | Token::String(_)
                | Token::Ident(_)
                | Token::LParen
                | Token::LBracket
                | Token::PrintString
                | Token::Proj1
                | Token::Proj2
        )
    }

    fn current(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn at_eof(&self) -> bool {
        matches!(self.current(), Token::Eof)
    }

    fn expect_eof(&self) -> Result<()> {
        if self.at_eof() {
            Ok(())
        } else {
            Err(Error::new(format!(
                "expected EOF, found {:?}",
                self.current()
            )))
        }
    }

    fn consume_let(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Let))
    }
    fn expect_let(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::Let), "let")
    }
    fn consume_rec(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Rec))
    }
    fn consume_dfun(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::DFun))
    }
    fn expect_fun(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::Fun), "fun")
    }
    fn expect_if(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::If), "if")
    }
    fn expect_then(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::Then), "then")
    }
    fn expect_else(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::Else), "else")
    }
    fn expect_in(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::In), "in")
    }
    fn expect_match(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::Match), "match")
    }
    fn expect_with(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::With), "with")
    }
    fn expect_eq(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::Eq), "=")
    }
    fn consume_arrow(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Arrow))
    }
    fn expect_arrow(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::Arrow), "->")
    }
    fn consume_and_kw(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::AndKw))
    }
    fn consume_and_and(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::AndAnd))
    }
    fn consume_or_or(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::OrOr))
    }
    fn consume_cons(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Cons))
    }
    fn consume_bar(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Bar))
    }
    fn consume_plus(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Plus))
    }
    fn consume_mult(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Mult))
    }
    fn consume_lt(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Lt))
    }
    fn consume_caret(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Caret))
    }
    fn consume_dot(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Dot))
    }
    fn consume_colon(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Colon))
    }
    fn consume_comma(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Comma))
    }
    fn consume_semi(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::Semi))
    }
    fn expect_semi_semi(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::SemiSemi), ";;")
    }
    fn expect_lparen(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::LParen), "(")
    }
    fn expect_rparen(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::RParen), ")")
    }
    fn expect_lbracket(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::LBracket), "[")
    }
    fn expect_rbracket(&mut self) -> Result<()> {
        self.expect(|t| matches!(t, Token::RBracket), "]")
    }
    fn consume_rbracket(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::RBracket))
    }
    fn consume_tlist(&mut self) -> bool {
        self.consume(|t| matches!(t, Token::TList))
    }

    fn expect_ident(&mut self) -> Result<String> {
        match self.current().clone() {
            Token::Ident(name) => {
                self.pos += 1;
                Ok(name)
            }
            other => Err(Error::new(format!(
                "expected identifier, found {:?}",
                other
            ))),
        }
    }

    fn consume(&mut self, pred: impl FnOnce(&Token) -> bool) -> bool {
        if pred(self.current()) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, pred: impl FnOnce(&Token) -> bool, expected: &str) -> Result<()> {
        if pred(self.current()) {
            self.pos += 1;
            Ok(())
        } else {
            Err(Error::new(format!(
                "expected {}, found {:?}",
                expected,
                self.current()
            )))
        }
    }
}

fn make_binop_fun(op: BinOp) -> Expr {
    Expr::Fun(
        "x".to_string(),
        Box::new(Expr::Fun(
            "y".to_string(),
            Box::new(Expr::BinOp(
                op,
                Box::new(Expr::Var("x".to_string())),
                Box::new(Expr::Var("y".to_string())),
            )),
        )),
    )
}

fn make_boolop_fun(op: BoolOp) -> Expr {
    Expr::Fun(
        "p".to_string(),
        Box::new(Expr::Fun(
            "q".to_string(),
            Box::new(Expr::BoolOp(
                op,
                Box::new(Expr::Var("p".to_string())),
                Box::new(Expr::Var("q".to_string())),
            )),
        )),
    )
}
