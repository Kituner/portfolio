use std::collections::{BTreeSet, HashMap, HashSet};

use crate::ast::{
    BinOp, Binding, BoolOp, DeclGroup, Expr, Pattern, RecBinding, TopLevel, pattern_vars,
};
use crate::parser::parse_programs;
use crate::types::{TyVar, Type};
use crate::{Error, Result};

pub type Subst = Vec<(TyVar, Type)>;
pub type TypeEnv = HashMap<String, Scheme>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scheme {
    pub vars: BTreeSet<TyVar>,
    pub ty: Type,
}

impl Scheme {
    pub fn mono(ty: Type) -> Self {
        Self {
            vars: BTreeSet::new(),
            ty,
        }
    }

    pub fn free_vars(&self) -> BTreeSet<TyVar> {
        let mut vars = self.ty.free_vars();
        for var in &self.vars {
            vars.remove(var);
        }
        vars
    }
}

#[derive(Debug, Clone)]
struct InferCtx {
    next_var: TyVar,
}

impl InferCtx {
    fn new(next_var: TyVar) -> Self {
        Self { next_var }
    }

    fn fresh(&mut self) -> Type {
        let var = self.next_var;
        self.next_var += 1;
        Type::Var(var)
    }
}

pub fn infer_program(input: &str) -> Result<Type> {
    let program = parse_programs(input)?;
    let next_var = program
        .iter()
        .filter_map(TopLevel::max_tyvar)
        .max()
        .map_or(0, |v| v + 1);
    let mut ctx = InferCtx::new(next_var);
    let mut env = TypeEnv::new();
    let mut last = None;
    for top in &program {
        let (next_env, ty) = infer_toplevel(&mut ctx, &env, top)?;
        env = next_env;
        last = Some(ty);
    }
    last.ok_or_else(|| Error::new("empty program"))
}

pub fn subst_type(subst: &Subst, ty: &Type) -> Type {
    let mut result = ty.clone();
    for (var, body) in subst {
        result = replace_type_var(*var, body, &result);
    }
    result
}

pub fn unify(eqs: Vec<(Type, Type)>) -> Result<Subst> {
    unify_inner(eqs)
}

pub fn alpha_eq(left: &Type, right: &Type) -> bool {
    fn go(
        left: &Type,
        right: &Type,
        forward: &mut HashMap<TyVar, TyVar>,
        reverse: &mut HashMap<TyVar, TyVar>,
    ) -> bool {
        match (left, right) {
            (Type::Int, Type::Int) | (Type::Bool, Type::Bool) | (Type::Str, Type::Str) => true,
            (Type::Var(a), Type::Var(b)) => {
                if let Some(mapped) = forward.get(a) {
                    mapped == b
                } else if reverse.contains_key(b) {
                    false
                } else {
                    forward.insert(*a, *b);
                    reverse.insert(*b, *a);
                    true
                }
            }
            (Type::Fun(a1, a2), Type::Fun(b1, b2)) | (Type::Pair(a1, a2), Type::Pair(b1, b2)) => {
                go(a1, b1, forward, reverse) && go(a2, b2, forward, reverse)
            }
            (Type::List(a), Type::List(b)) => go(a, b, forward, reverse),
            _ => false,
        }
    }
    go(left, right, &mut HashMap::new(), &mut HashMap::new())
}

fn infer_toplevel(ctx: &mut InferCtx, env: &TypeEnv, top: &TopLevel) -> Result<(TypeEnv, Type)> {
    match top {
        TopLevel::Expr(expr) => {
            let (subst, ty) = infer_expr(ctx, env, expr)?;
            Ok((subst_tyenv(&subst, env), subst_type(&subst, &ty)))
        }
        TopLevel::DeclGroups(groups) => {
            let mut current_env = env.clone();
            let mut last = Type::Int;
            for group in groups {
                let (next_env, ty) = infer_decl_group(ctx, &current_env, group)?;
                current_env = next_env;
                last = ty;
            }
            Ok((current_env, last))
        }
    }
}

fn infer_decl_group(
    ctx: &mut InferCtx,
    env: &TypeEnv,
    group: &DeclGroup,
) -> Result<(TypeEnv, Type)> {
    match group {
        DeclGroup::Let(bindings) => {
            let (_, env, ty) = infer_let_group(ctx, env, bindings)?;
            Ok((env, ty))
        }
        DeclGroup::LetRec(bindings) => {
            let (_, env, ty) = infer_rec_group(ctx, env, bindings)?;
            Ok((env, ty))
        }
    }
}

fn infer_let_group(
    ctx: &mut InferCtx,
    env: &TypeEnv,
    bindings: &[Binding],
) -> Result<(Subst, TypeEnv, Type)> {
    check_unique_names(bindings.iter().map(|b| b.name.as_str()))?;
    let mut subst = Vec::new();
    let mut inferred = Vec::new();
    for binding in bindings {
        let env_i = subst_tyenv(&subst, env);
        let (si, ti) = infer_expr(ctx, &env_i, &binding.expr)?;
        subst = compose(&si, &subst);
        inferred.push((binding.name.clone(), subst_type(&subst, &ti)));
    }

    let base_env = subst_tyenv(&subst, env);
    let mut new_env = base_env.clone();
    let mut last = Type::Int;
    for (name, ty) in inferred {
        let ty = subst_type(&subst, &ty);
        last = ty.clone();
        new_env.insert(name, generalize(&base_env, &ty));
    }
    Ok((subst, new_env, last))
}

fn infer_rec_group(
    ctx: &mut InferCtx,
    env: &TypeEnv,
    bindings: &[RecBinding],
) -> Result<(Subst, TypeEnv, Type)> {
    check_unique_names(bindings.iter().map(|b| b.name.as_str()))?;
    let mut assumed = Vec::new();
    let mut rec_env = env.clone();
    for binding in bindings {
        let ty = ctx.fresh();
        rec_env.insert(binding.name.clone(), Scheme::mono(ty.clone()));
        assumed.push((binding.name.clone(), ty));
    }

    let mut subst = Vec::new();
    for (binding, (_, assumed_ty)) in bindings.iter().zip(assumed.iter()) {
        let env_i = subst_tyenv(&subst, &rec_env);
        let (si, inferred_ty) = infer_expr(ctx, &env_i, &binding.expr)?;
        subst = compose(&si, &subst);
        let s_unify = unify(vec![(
            subst_type(&subst, assumed_ty),
            subst_type(&subst, &inferred_ty),
        )])?;
        subst = compose(&s_unify, &subst);
    }

    let base_env = subst_tyenv(&subst, env);
    let mut new_env = base_env.clone();
    let mut last = Type::Int;
    for (name, assumed_ty) in assumed {
        let ty = subst_type(&subst, &assumed_ty);
        last = ty.clone();
        new_env.insert(name, generalize(&base_env, &ty));
    }
    Ok((subst, new_env, last))
}

fn infer_expr(ctx: &mut InferCtx, env: &TypeEnv, expr: &Expr) -> Result<(Subst, Type)> {
    match expr {
        Expr::Var(name) => {
            let scheme = env
                .get(name)
                .ok_or_else(|| Error::new(format!("variable not bound: {}", name)))?;
            Ok((Vec::new(), instantiate(ctx, scheme)))
        }
        Expr::Int(_) => Ok((Vec::new(), Type::Int)),
        Expr::Bool(_) => Ok((Vec::new(), Type::Bool)),
        Expr::String(_) => Ok((Vec::new(), Type::Str)),
        Expr::BinOp(op, left, right) => infer_binop(ctx, env, *op, left, right),
        Expr::BoolOp(op, left, right) => infer_boolop(ctx, env, *op, left, right),
        Expr::If(cond, then_expr, else_expr) => {
            let (s1, t1) = infer_expr(ctx, env, cond)?;
            let env1 = subst_tyenv(&s1, env);
            let (s2, t2) = infer_expr(ctx, &env1, then_expr)?;
            let env2 = subst_tyenv(&compose(&s2, &s1), env);
            let (s3, t3) = infer_expr(ctx, &env2, else_expr)?;
            let s123 = compose(&s3, &compose(&s2, &s1));
            let s4 = unify(vec![
                (subst_type(&s123, &t1), Type::Bool),
                (subst_type(&s123, &t2), subst_type(&s123, &t3)),
            ])?;
            let subst = compose(&s4, &s123);
            Ok((subst.clone(), subst_type(&subst, &t2)))
        }
        Expr::Let(bindings, body) => {
            let (s1, env2, _) = infer_let_group(ctx, env, bindings)?;
            let (s2, body_ty) = infer_expr(ctx, &env2, body)?;
            let subst = compose(&s2, &s1);
            Ok((subst.clone(), subst_type(&subst, &body_ty)))
        }
        Expr::LetRec(bindings, body) => {
            let (s1, env2, _) = infer_rec_group(ctx, env, bindings)?;
            let (s2, body_ty) = infer_expr(ctx, &env2, body)?;
            let subst = compose(&s2, &s1);
            Ok((subst.clone(), subst_type(&subst, &body_ty)))
        }
        Expr::Fun(param, body) => {
            let dom = ctx.fresh();
            let mut env2 = env.clone();
            env2.insert(param.clone(), Scheme::mono(dom.clone()));
            let (subst, body_ty) = infer_expr(ctx, &env2, body)?;
            Ok((
                subst.clone(),
                Type::fun(subst_type(&subst, &dom), subst_type(&subst, &body_ty)),
            ))
        }
        Expr::DynFun(param, body) => {
            let dom = ctx.fresh();
            let mut env2 = env.clone();
            env2.insert(param.clone(), Scheme::mono(dom.clone()));
            let (subst, body_ty) = infer_expr(ctx, &env2, body)?;
            Ok((
                subst.clone(),
                Type::fun(subst_type(&subst, &dom), subst_type(&subst, &body_ty)),
            ))
        }
        Expr::FunAnnot(param, ty, body) => {
            let mut env2 = env.clone();
            env2.insert(param.clone(), Scheme::mono(ty.clone()));
            let (subst, body_ty) = infer_expr(ctx, &env2, body)?;
            Ok((
                subst.clone(),
                Type::fun(subst_type(&subst, ty), subst_type(&subst, &body_ty)),
            ))
        }
        Expr::App(func, arg) => {
            let (s1, t1) = infer_expr(ctx, env, func)?;
            let env1 = subst_tyenv(&s1, env);
            let (s2, t2) = infer_expr(ctx, &env1, arg)?;
            let result_ty = ctx.fresh();
            let s12 = compose(&s2, &s1);
            let s3 = unify(vec![(
                subst_type(&s2, &t1),
                Type::fun(t2.clone(), result_ty.clone()),
            )])?;
            let subst = compose(&s3, &s12);
            Ok((subst.clone(), subst_type(&subst, &result_ty)))
        }
        Expr::Nil => Ok((Vec::new(), Type::list(ctx.fresh()))),
        Expr::Cons(head, tail) => {
            let (s1, t1) = infer_expr(ctx, env, head)?;
            let env1 = subst_tyenv(&s1, env);
            let (s2, t2) = infer_expr(ctx, &env1, tail)?;
            let s12 = compose(&s2, &s1);
            let s3 = unify(vec![(
                subst_type(&s12, &t2),
                Type::list(subst_type(&s12, &t1)),
            )])?;
            let subst = compose(&s3, &s12);
            Ok((subst.clone(), subst_type(&subst, &t2)))
        }
        Expr::Match(scrutinee, arms) => infer_match(ctx, env, scrutinee, arms),
        Expr::Annot(inner, ty) => {
            let (s1, t1) = infer_expr(ctx, env, inner)?;
            let s2 = unify(vec![(subst_type(&s1, &t1), subst_type(&s1, ty))])?;
            let subst = compose(&s2, &s1);
            Ok((subst.clone(), subst_type(&subst, ty)))
        }
        Expr::StrConcat(left, right) => {
            let (subst, _) = infer_two_arg_prim(ctx, env, left, right, Type::Str, Type::Str)?;
            Ok((subst, Type::Str))
        }
        Expr::PrintString(expr) => {
            let (s1, t1) = infer_expr(ctx, env, expr)?;
            let s2 = unify(vec![(subst_type(&s1, &t1), Type::Str)])?;
            let subst = compose(&s2, &s1);
            Ok((subst, Type::Str))
        }
        Expr::StrNth(text, index) => {
            let (subst, _) = infer_two_arg_prim(ctx, env, text, index, Type::Str, Type::Int)?;
            Ok((subst, Type::Str))
        }
        Expr::Pair(left, right) => {
            let (s1, t1) = infer_expr(ctx, env, left)?;
            let env1 = subst_tyenv(&s1, env);
            let (s2, t2) = infer_expr(ctx, &env1, right)?;
            let subst = compose(&s2, &s1);
            Ok((
                subst.clone(),
                Type::pair(subst_type(&subst, &t1), subst_type(&subst, &t2)),
            ))
        }
        Expr::Proj1(expr) => infer_projection(ctx, env, expr, true),
        Expr::Proj2(expr) => infer_projection(ctx, env, expr, false),
    }
}

fn infer_binop(
    ctx: &mut InferCtx,
    env: &TypeEnv,
    op: BinOp,
    left: &Expr,
    right: &Expr,
) -> Result<(Subst, Type)> {
    let result = match op {
        BinOp::Plus | BinOp::Mult => Type::Int,
        BinOp::Lt => Type::Bool,
    };
    let (subst, _) = infer_two_arg_prim(ctx, env, left, right, Type::Int, Type::Int)?;
    Ok((subst, result))
}

fn infer_boolop(
    ctx: &mut InferCtx,
    env: &TypeEnv,
    _op: BoolOp,
    left: &Expr,
    right: &Expr,
) -> Result<(Subst, Type)> {
    let (subst, _) = infer_two_arg_prim(ctx, env, left, right, Type::Bool, Type::Bool)?;
    Ok((subst, Type::Bool))
}

fn infer_two_arg_prim(
    ctx: &mut InferCtx,
    env: &TypeEnv,
    left: &Expr,
    right: &Expr,
    left_ty: Type,
    right_ty: Type,
) -> Result<(Subst, Type)> {
    let (s1, t1) = infer_expr(ctx, env, left)?;
    let env1 = subst_tyenv(&s1, env);
    let (s2, t2) = infer_expr(ctx, &env1, right)?;
    let s12 = compose(&s2, &s1);
    let s3 = unify(vec![
        (subst_type(&s12, &t1), left_ty),
        (subst_type(&s12, &t2), right_ty),
    ])?;
    Ok((compose(&s3, &s12), Type::Int))
}

fn infer_projection(
    ctx: &mut InferCtx,
    env: &TypeEnv,
    expr: &Expr,
    first: bool,
) -> Result<(Subst, Type)> {
    let (s1, t1) = infer_expr(ctx, env, expr)?;
    let left = ctx.fresh();
    let right = ctx.fresh();
    let s2 = unify(vec![(
        subst_type(&s1, &t1),
        Type::pair(left.clone(), right.clone()),
    )])?;
    let subst = compose(&s2, &s1);
    let result = if first { left } else { right };
    Ok((subst.clone(), subst_type(&subst, &result)))
}

fn infer_match(
    ctx: &mut InferCtx,
    env: &TypeEnv,
    scrutinee: &Expr,
    arms: &[(Pattern, Expr)],
) -> Result<(Subst, Type)> {
    let (s0, scrut_ty) = infer_expr(ctx, env, scrutinee)?;
    let result_ty = ctx.fresh();
    let mut subst = s0;

    for (pattern, expr) in arms {
        check_unique_names(pattern_vars(pattern).iter().map(String::as_str))?;
        let scrut_ty_i = subst_type(&subst, &scrut_ty);
        let (sp, bindings) = infer_pattern(ctx, pattern, &scrut_ty_i)?;
        subst = compose(&sp, &subst);

        let mut branch_env = subst_tyenv(&subst, env);
        for (name, ty) in bindings {
            branch_env.insert(name, Scheme::mono(subst_type(&subst, &ty)));
        }
        let (se, branch_ty) = infer_expr(ctx, &branch_env, expr)?;
        subst = compose(&se, &subst);
        let sr = unify(vec![(
            subst_type(&subst, &result_ty),
            subst_type(&subst, &branch_ty),
        )])?;
        subst = compose(&sr, &subst);
    }

    Ok((subst.clone(), subst_type(&subst, &result_ty)))
}

fn infer_pattern(
    ctx: &mut InferCtx,
    pattern: &Pattern,
    expected: &Type,
) -> Result<(Subst, Vec<(String, Type)>)> {
    let mut constraints = Vec::new();
    let mut bindings = Vec::new();
    collect_pattern_constraints(
        ctx,
        pattern,
        expected.clone(),
        &mut constraints,
        &mut bindings,
    );
    let subst = unify(constraints)?;
    let bindings = bindings
        .into_iter()
        .map(|(name, ty)| (name, subst_type(&subst, &ty)))
        .collect();
    Ok((subst, bindings))
}

fn collect_pattern_constraints(
    ctx: &mut InferCtx,
    pattern: &Pattern,
    expected: Type,
    constraints: &mut Vec<(Type, Type)>,
    bindings: &mut Vec<(String, Type)>,
) {
    match pattern {
        Pattern::Var(name) => bindings.push((name.clone(), expected)),
        Pattern::Int(_) => constraints.push((expected, Type::Int)),
        Pattern::Bool(_) => constraints.push((expected, Type::Bool)),
        Pattern::Nil => constraints.push((expected, Type::list(ctx.fresh()))),
        Pattern::Cons(head, tail) => {
            let elem = ctx.fresh();
            constraints.push((expected, Type::list(elem.clone())));
            collect_pattern_constraints(ctx, head, elem.clone(), constraints, bindings);
            collect_pattern_constraints(ctx, tail, Type::list(elem), constraints, bindings);
        }
    }
}

fn instantiate(ctx: &mut InferCtx, scheme: &Scheme) -> Type {
    let subst = scheme.vars.iter().map(|var| (*var, ctx.fresh())).collect();
    subst_type(&subst, &scheme.ty)
}

fn generalize(env: &TypeEnv, ty: &Type) -> Scheme {
    let mut vars = ty.free_vars();
    for var in freevar_tyenv(env) {
        vars.remove(&var);
    }
    Scheme {
        vars,
        ty: ty.clone(),
    }
}

fn freevar_tyenv(env: &TypeEnv) -> BTreeSet<TyVar> {
    let mut vars = BTreeSet::new();
    for scheme in env.values() {
        vars.extend(scheme.free_vars());
    }
    vars
}

fn subst_tyenv(subst: &Subst, env: &TypeEnv) -> TypeEnv {
    env.iter()
        .map(|(name, scheme)| (name.clone(), subst_scheme(subst, scheme)))
        .collect()
}

fn subst_scheme(subst: &Subst, scheme: &Scheme) -> Scheme {
    let filtered = subst
        .iter()
        .filter(|(var, _)| !scheme.vars.contains(var))
        .cloned()
        .collect();
    Scheme {
        vars: scheme.vars.clone(),
        ty: subst_type(&filtered, &scheme.ty),
    }
}

fn compose(after: &Subst, before: &Subst) -> Subst {
    let mut composed = before.clone();
    composed.extend(after.iter().cloned());
    composed
}

fn unify_inner(eqs: Vec<(Type, Type)>) -> Result<Subst> {
    let Some(((left, right), tail)) = split_first_owned(eqs) else {
        return Ok(Vec::new());
    };

    if left == right {
        return unify_inner(tail);
    }

    match (left, right) {
        (Type::Fun(a1, b1), Type::Fun(a2, b2)) => {
            let mut eqs = vec![(*a1, *a2), (*b1, *b2)];
            eqs.extend(tail);
            unify_inner(eqs)
        }
        (Type::List(a), Type::List(b)) => {
            let mut eqs = vec![(*a, *b)];
            eqs.extend(tail);
            unify_inner(eqs)
        }
        (Type::Pair(a1, b1), Type::Pair(a2, b2)) => {
            let mut eqs = vec![(*a1, *a2), (*b1, *b2)];
            eqs.extend(tail);
            unify_inner(eqs)
        }
        (Type::Var(var), ty) | (ty, Type::Var(var)) => {
            if ty.free_vars().contains(&var) {
                Err(Error::new("occur check failed"))
            } else {
                let subst_one = vec![(var, ty.clone())];
                let tail = subst_eqs(&subst_one, &tail);
                let mut subst = subst_one;
                subst.extend(unify_inner(tail)?);
                Ok(subst)
            }
        }
        (a, b) => Err(Error::new(format!("cannot unify {} and {}", a, b))),
    }
}

fn subst_eqs(subst: &Subst, eqs: &[(Type, Type)]) -> Vec<(Type, Type)> {
    eqs.iter()
        .map(|(left, right)| (subst_type(subst, left), subst_type(subst, right)))
        .collect()
}

fn split_first_owned<T>(mut items: Vec<T>) -> Option<(T, Vec<T>)> {
    if items.is_empty() {
        None
    } else {
        let first = items.remove(0);
        Some((first, items))
    }
}

fn replace_type_var(var: TyVar, body: &Type, ty: &Type) -> Type {
    match ty {
        Type::Int => Type::Int,
        Type::Bool => Type::Bool,
        Type::Str => Type::Str,
        Type::Var(current) if *current == var => body.clone(),
        Type::Var(current) => Type::Var(*current),
        Type::Fun(arg, ret) => Type::fun(
            replace_type_var(var, body, arg),
            replace_type_var(var, body, ret),
        ),
        Type::List(elem) => Type::list(replace_type_var(var, body, elem)),
        Type::Pair(left, right) => Type::pair(
            replace_type_var(var, body, left),
            replace_type_var(var, body, right),
        ),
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
