use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;

use crate::ast::{
    BinOp, Binding, BoolOp, DeclGroup, Expr, Pattern, RecBinding, TopLevel, pattern_vars,
};
use crate::parser::parse_programs;
use crate::{Error, Result};

#[derive(Clone)]
pub enum Value {
    Int(i64),
    Bool(bool),
    String(String),
    Pair(Box<Value>, Box<Value>),
    Nil,
    Cons(Box<Value>, Box<Value>),
    Closure { param: String, body: Expr, env: Env },
    DynClosure { param: String, body: Expr },
}

#[derive(Clone)]
pub struct Env(Rc<EnvFrame>);

struct EnvFrame {
    parent: Option<Env>,
    values: RefCell<HashMap<String, Value>>,
}

impl Env {
    fn empty() -> Self {
        Self(Rc::new(EnvFrame {
            parent: None,
            values: RefCell::new(HashMap::new()),
        }))
    }

    fn child(parent: &Env) -> Self {
        Self(Rc::new(EnvFrame {
            parent: Some(parent.clone()),
            values: RefCell::new(HashMap::new()),
        }))
    }

    fn extend(parent: &Env, name: String, value: Value) -> Self {
        let env = Self::child(parent);
        env.insert(name, value);
        env
    }

    fn insert(&self, name: String, value: Value) {
        self.0.values.borrow_mut().insert(name, value);
    }

    fn lookup(&self, name: &str) -> Option<Value> {
        if let Some(value) = self.0.values.borrow().get(name) {
            Some(value.clone())
        } else if let Some(parent) = &self.0.parent {
            parent.lookup(name)
        } else {
            None
        }
    }
}

pub fn eval_program(input: &str) -> Result<Value> {
    let program = parse_programs(input)?;
    let mut env = Env::empty();
    let mut last = None;
    for top in &program {
        let (next_env, value) = eval_toplevel(&env, top)?;
        env = next_env;
        last = Some(value);
    }
    last.ok_or_else(|| Error::new("empty program"))
}

fn eval_toplevel(env: &Env, top: &TopLevel) -> Result<(Env, Value)> {
    match top {
        TopLevel::Expr(expr) => Ok((env.clone(), eval_expr(env, expr)?)),
        TopLevel::DeclGroups(groups) => {
            let mut current_env = env.clone();
            let mut last = Value::Int(0);
            for group in groups {
                let (next_env, value) = eval_decl_group(&current_env, group)?;
                current_env = next_env;
                last = value;
            }
            Ok((current_env, last))
        }
    }
}

fn eval_decl_group(env: &Env, group: &DeclGroup) -> Result<(Env, Value)> {
    match group {
        DeclGroup::Let(bindings) => eval_let_group(env, bindings),
        DeclGroup::LetRec(bindings) => eval_rec_group(env, bindings),
    }
}

fn eval_let_group(env: &Env, bindings: &[Binding]) -> Result<(Env, Value)> {
    check_unique_names(bindings.iter().map(|b| b.name.as_str()))?;
    let mut values = Vec::new();
    for binding in bindings {
        values.push((binding.name.clone(), eval_expr(env, &binding.expr)?));
    }
    let new_env = Env::child(env);
    let mut last = Value::Int(0);
    for (name, value) in values {
        last = value.clone();
        new_env.insert(name, value);
    }
    Ok((new_env, last))
}

fn eval_rec_group(env: &Env, bindings: &[RecBinding]) -> Result<(Env, Value)> {
    check_unique_names(bindings.iter().map(|b| b.name.as_str()))?;
    let rec_env = Env::child(env);
    let mut last = Value::Int(0);
    for binding in bindings {
        let value = make_recursive_value(&binding.expr, &rec_env)?;
        last = value.clone();
        rec_env.insert(binding.name.clone(), value);
    }
    Ok((rec_env, last))
}

fn make_recursive_value(expr: &Expr, env: &Env) -> Result<Value> {
    match expr {
        Expr::Fun(param, body) => Ok(Value::Closure {
            param: param.clone(),
            body: body.as_ref().clone(),
            env: env.clone(),
        }),
        Expr::DynFun(param, body) => Ok(Value::DynClosure {
            param: param.clone(),
            body: body.as_ref().clone(),
        }),
        Expr::Annot(inner, _) => make_recursive_value(inner, env),
        _ => Err(Error::new("let rec requires a function expression")),
    }
}

fn eval_expr(env: &Env, expr: &Expr) -> Result<Value> {
    match expr {
        Expr::Var(name) => env
            .lookup(name)
            .ok_or_else(|| Error::new(format!("variable not bound: {}", name))),
        Expr::Int(value) => Ok(Value::Int(*value)),
        Expr::Bool(value) => Ok(Value::Bool(*value)),
        Expr::String(value) => Ok(Value::String(value.clone())),
        Expr::BinOp(op, left, right) => {
            let left = eval_expr(env, left)?;
            let right = eval_expr(env, right)?;
            apply_binop(*op, left, right)
        }
        Expr::BoolOp(BoolOp::And, left, right) => match eval_expr(env, left)? {
            Value::Bool(false) => Ok(Value::Bool(false)),
            Value::Bool(true) => match eval_expr(env, right)? {
                Value::Bool(value) => Ok(Value::Bool(value)),
                _ => Err(Error::new("both arguments must be boolean: &&")),
            },
            _ => Err(Error::new("both arguments must be boolean: &&")),
        },
        Expr::BoolOp(BoolOp::Or, left, right) => match eval_expr(env, left)? {
            Value::Bool(true) => Ok(Value::Bool(true)),
            Value::Bool(false) => match eval_expr(env, right)? {
                Value::Bool(value) => Ok(Value::Bool(value)),
                _ => Err(Error::new("both arguments must be boolean: ||")),
            },
            _ => Err(Error::new("both arguments must be boolean: ||")),
        },
        Expr::If(cond, then_expr, else_expr) => match eval_expr(env, cond)? {
            Value::Bool(true) => eval_expr(env, then_expr),
            Value::Bool(false) => eval_expr(env, else_expr),
            _ => Err(Error::new("test expression must be boolean: if")),
        },
        Expr::Let(bindings, body) => {
            let (new_env, _) = eval_let_group(env, bindings)?;
            eval_expr(&new_env, body)
        }
        Expr::LetRec(bindings, body) => {
            let (new_env, _) = eval_rec_group(env, bindings)?;
            eval_expr(&new_env, body)
        }
        Expr::Fun(param, body) => Ok(Value::Closure {
            param: param.clone(),
            body: body.as_ref().clone(),
            env: env.clone(),
        }),
        Expr::DynFun(param, body) => Ok(Value::DynClosure {
            param: param.clone(),
            body: body.as_ref().clone(),
        }),
        Expr::App(func, arg) => {
            let func = eval_expr(env, func)?;
            let arg = eval_expr(env, arg)?;
            apply_function(env, func, arg)
        }
        Expr::Nil => Ok(Value::Nil),
        Expr::Cons(head, tail) => Ok(Value::Cons(
            Box::new(eval_expr(env, head)?),
            Box::new(eval_expr(env, tail)?),
        )),
        Expr::Match(scrutinee, arms) => {
            let value = eval_expr(env, scrutinee)?;
            for (pattern, branch) in arms {
                check_unique_names(pattern_vars(pattern).iter().map(String::as_str))?;
                if let Some(bindings) = match_pattern(pattern, &value)? {
                    let branch_env = Env::child(env);
                    for (name, value) in bindings {
                        branch_env.insert(name, value);
                    }
                    return eval_expr(&branch_env, branch);
                }
            }
            Err(Error::new("pattern matching failed"))
        }
        Expr::Annot(expr, _) => eval_expr(env, expr),
        Expr::FunAnnot(param, _, body) => Ok(Value::Closure {
            param: param.clone(),
            body: body.as_ref().clone(),
            env: env.clone(),
        }),
        Expr::StrConcat(left, right) => match (eval_expr(env, left)?, eval_expr(env, right)?) {
            (Value::String(a), Value::String(b)) => Ok(Value::String(format!("{}{}", a, b))),
            _ => Err(Error::new("string concatenation requires strings")),
        },
        Expr::PrintString(expr) => match eval_expr(env, expr)? {
            Value::String(value) => {
                println!("{}", value);
                Ok(Value::String(value))
            }
            _ => Err(Error::new("print_string requires a string")),
        },
        Expr::StrNth(text, index) => match (eval_expr(env, text)?, eval_expr(env, index)?) {
            (Value::String(text), Value::Int(index)) => {
                let chars: Vec<char> = text.chars().collect();
                if index < 0 || index as usize >= chars.len() {
                    Err(Error::new("index out of bounds"))
                } else {
                    Ok(Value::String(chars[index as usize].to_string()))
                }
            }
            _ => Err(Error::new("string indexing requires string and int")),
        },
        Expr::Pair(left, right) => Ok(Value::Pair(
            Box::new(eval_expr(env, left)?),
            Box::new(eval_expr(env, right)?),
        )),
        Expr::Proj1(expr) => match eval_expr(env, expr)? {
            Value::Pair(left, _) => Ok(*left),
            _ => Err(Error::new("proj1 requires a pair")),
        },
        Expr::Proj2(expr) => match eval_expr(env, expr)? {
            Value::Pair(_, right) => Ok(*right),
            _ => Err(Error::new("proj2 requires a pair")),
        },
    }
}

fn apply_binop(op: BinOp, left: Value, right: Value) -> Result<Value> {
    match (op, left, right) {
        (BinOp::Plus, Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
        (BinOp::Mult, Value::Int(a), Value::Int(b)) => Ok(Value::Int(a * b)),
        (BinOp::Lt, Value::Int(a), Value::Int(b)) => Ok(Value::Bool(a < b)),
        (BinOp::Plus, _, _) => Err(Error::new("both arguments must be integer: +")),
        (BinOp::Mult, _, _) => Err(Error::new("both arguments must be integer: *")),
        (BinOp::Lt, _, _) => Err(Error::new("both arguments must be integer: <")),
    }
}

fn apply_function(call_env: &Env, func: Value, arg: Value) -> Result<Value> {
    match func {
        Value::Closure { param, body, env } => {
            let env = Env::extend(&env, param, arg);
            eval_expr(&env, &body)
        }
        Value::DynClosure { param, body } => {
            let env = Env::extend(call_env, param, arg);
            eval_expr(&env, &body)
        }
        _ => Err(Error::new("non-function value is applied")),
    }
}

fn match_pattern(pattern: &Pattern, value: &Value) -> Result<Option<Vec<(String, Value)>>> {
    match (pattern, value) {
        (Pattern::Var(name), value) => Ok(Some(vec![(name.clone(), value.clone())])),
        (Pattern::Int(a), Value::Int(b)) if a == b => Ok(Some(Vec::new())),
        (Pattern::Bool(a), Value::Bool(b)) if a == b => Ok(Some(Vec::new())),
        (Pattern::Nil, Value::Nil) => Ok(Some(Vec::new())),
        (Pattern::Cons(ph, pt), Value::Cons(vh, vt)) => {
            let Some(mut left) = match_pattern(ph, vh)? else {
                return Ok(None);
            };
            let Some(right) = match_pattern(pt, vt)? else {
                return Ok(None);
            };
            left.extend(right);
            Ok(Some(left))
        }
        _ => Ok(None),
    }
}

fn check_unique_names<'a>(names: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = HashSet::new();
    for name in names {
        if !seen.insert(name.to_string()) {
            return Err(Error::new(format!("duplicate binding: {}", name)));
        }
    }
    Ok(())
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Pair(a1, a2), Value::Pair(b1, b2)) => a1 == b1 && a2 == b2,
            (Value::Nil, Value::Nil) => true,
            (Value::Cons(a1, a2), Value::Cons(b1, b2)) => a1 == b1 && a2 == b2,
            _ => false,
        }
    }
}

impl Eq for Value {}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self)
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(value) => write!(f, "{}", value),
            Value::Bool(value) => write!(f, "{}", value),
            Value::String(value) => write!(f, "{}", value),
            Value::Pair(left, right) => write!(f, "( {}, {} )", left, right),
            Value::Nil => write!(f, "[]"),
            Value::Cons(_, _) => write!(f, "{}", format_list(self)),
            Value::Closure { .. } | Value::DynClosure { .. } => write!(f, "<fun>"),
        }
    }
}

fn format_list(value: &Value) -> String {
    let mut elems = Vec::new();
    let mut current = value;
    loop {
        match current {
            Value::Nil => return format!("[{}]", elems.join("; ")),
            Value::Cons(head, tail) => {
                elems.push(head.to_string());
                current = tail;
            }
            other => {
                elems.push(format!(":: {}", other));
                return format!("[{}]", elems.join("; "));
            }
        }
    }
}
