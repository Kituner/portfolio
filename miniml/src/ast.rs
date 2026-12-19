use crate::types::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Plus,
    Mult,
    Lt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoolOp {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Var(String),
    Int(i64),
    Bool(bool),
    String(String),
    BinOp(BinOp, Box<Expr>, Box<Expr>),
    BoolOp(BoolOp, Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Let(Vec<Binding>, Box<Expr>),
    LetRec(Vec<RecBinding>, Box<Expr>),
    Fun(String, Box<Expr>),
    DynFun(String, Box<Expr>),
    App(Box<Expr>, Box<Expr>),
    Nil,
    Cons(Box<Expr>, Box<Expr>),
    Match(Box<Expr>, Vec<(Pattern, Expr)>),
    Annot(Box<Expr>, Type),
    FunAnnot(String, Type, Box<Expr>),
    StrConcat(Box<Expr>, Box<Expr>),
    PrintString(Box<Expr>),
    StrNth(Box<Expr>, Box<Expr>),
    Pair(Box<Expr>, Box<Expr>),
    Proj1(Box<Expr>),
    Proj2(Box<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub name: String,
    pub expr: Expr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecBinding {
    pub name: String,
    pub expr: Expr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    Var(String),
    Int(i64),
    Bool(bool),
    Nil,
    Cons(Box<Pattern>, Box<Pattern>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclGroup {
    Let(Vec<Binding>),
    LetRec(Vec<RecBinding>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopLevel {
    Expr(Expr),
    DeclGroups(Vec<DeclGroup>),
}

pub type Program = Vec<TopLevel>;

impl Expr {
    pub fn fun_many(params: Vec<String>, body: Expr) -> Expr {
        params
            .into_iter()
            .rev()
            .fold(body, |body, param| Expr::Fun(param, Box::new(body)))
    }

    pub fn dyn_fun_many(params: Vec<String>, body: Expr) -> Expr {
        params
            .into_iter()
            .rev()
            .fold(body, |body, param| Expr::DynFun(param, Box::new(body)))
    }

    pub fn app(func: Expr, arg: Expr) -> Expr {
        Expr::App(Box::new(func), Box::new(arg))
    }

    pub fn max_tyvar(&self) -> Option<u32> {
        let mut max = None;
        self.collect_max_tyvar(&mut max);
        max
    }

    fn collect_max_tyvar(&self, max: &mut Option<u32>) {
        match self {
            Expr::Annot(expr, ty) => {
                update_max(max, ty.max_var());
                expr.collect_max_tyvar(max);
            }
            Expr::FunAnnot(_, ty, body) => {
                update_max(max, ty.max_var());
                body.collect_max_tyvar(max);
            }
            Expr::BinOp(_, a, b)
            | Expr::BoolOp(_, a, b)
            | Expr::App(a, b)
            | Expr::Cons(a, b)
            | Expr::StrConcat(a, b)
            | Expr::StrNth(a, b)
            | Expr::Pair(a, b) => {
                a.collect_max_tyvar(max);
                b.collect_max_tyvar(max);
            }
            Expr::If(a, b, c) => {
                a.collect_max_tyvar(max);
                b.collect_max_tyvar(max);
                c.collect_max_tyvar(max);
            }
            Expr::Let(bindings, body) => {
                for binding in bindings {
                    binding.expr.collect_max_tyvar(max);
                }
                body.collect_max_tyvar(max);
            }
            Expr::LetRec(bindings, body) => {
                for binding in bindings {
                    binding.expr.collect_max_tyvar(max);
                }
                body.collect_max_tyvar(max);
            }
            Expr::Fun(_, body)
            | Expr::DynFun(_, body)
            | Expr::PrintString(body)
            | Expr::Proj1(body)
            | Expr::Proj2(body) => body.collect_max_tyvar(max),
            Expr::Match(scrutinee, arms) => {
                scrutinee.collect_max_tyvar(max);
                for (_, expr) in arms {
                    expr.collect_max_tyvar(max);
                }
            }
            Expr::Var(_) | Expr::Int(_) | Expr::Bool(_) | Expr::String(_) | Expr::Nil => {}
        }
    }
}

impl TopLevel {
    pub fn max_tyvar(&self) -> Option<u32> {
        let mut max = None;
        match self {
            TopLevel::Expr(expr) => expr.collect_max_tyvar(&mut max),
            TopLevel::DeclGroups(groups) => {
                for group in groups {
                    match group {
                        DeclGroup::Let(bindings) => {
                            for binding in bindings {
                                binding.expr.collect_max_tyvar(&mut max);
                            }
                        }
                        DeclGroup::LetRec(bindings) => {
                            for binding in bindings {
                                binding.expr.collect_max_tyvar(&mut max);
                            }
                        }
                    }
                }
            }
        }
        max
    }
}

pub fn pattern_vars(pattern: &Pattern) -> Vec<String> {
    let mut vars = Vec::new();
    collect_pattern_vars(pattern, &mut vars);
    vars
}

fn collect_pattern_vars(pattern: &Pattern, vars: &mut Vec<String>) {
    match pattern {
        Pattern::Var(name) => vars.push(name.clone()),
        Pattern::Cons(head, tail) => {
            collect_pattern_vars(head, vars);
            collect_pattern_vars(tail, vars);
        }
        Pattern::Int(_) | Pattern::Bool(_) | Pattern::Nil => {}
    }
}

fn update_max(max: &mut Option<u32>, candidate: Option<u32>) {
    if let Some(candidate) = candidate {
        if max.map_or(true, |current| candidate > current) {
            *max = Some(candidate);
        }
    }
}
