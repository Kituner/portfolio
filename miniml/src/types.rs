use std::collections::BTreeSet;

pub type TyVar = u32;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Type {
    Int,
    Bool,
    Str,
    Var(TyVar),
    Fun(Box<Type>, Box<Type>),
    List(Box<Type>),
    Pair(Box<Type>, Box<Type>),
}

impl Type {
    pub fn fun(arg: Type, ret: Type) -> Self {
        Self::Fun(Box::new(arg), Box::new(ret))
    }

    pub fn list(elem: Type) -> Self {
        Self::List(Box::new(elem))
    }

    pub fn pair(left: Type, right: Type) -> Self {
        Self::Pair(Box::new(left), Box::new(right))
    }

    pub fn free_vars(&self) -> BTreeSet<TyVar> {
        let mut vars = BTreeSet::new();
        self.collect_free_vars(&mut vars);
        vars
    }

    pub fn max_var(&self) -> Option<TyVar> {
        self.free_vars().into_iter().max()
    }

    fn collect_free_vars(&self, vars: &mut BTreeSet<TyVar>) {
        match self {
            Type::Int | Type::Bool | Type::Str => {}
            Type::Var(v) => {
                vars.insert(*v);
            }
            Type::Fun(a, b) | Type::Pair(a, b) => {
                a.collect_free_vars(vars);
                b.collect_free_vars(vars);
            }
            Type::List(t) => t.collect_free_vars(vars),
        }
    }
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", string_of_type(self))
    }
}

pub fn type_var_name(id: TyVar) -> String {
    let letter = ((id % 26) as u8 + b'a') as char;
    let suffix = id / 26;
    if suffix == 0 {
        format!("'{}", letter)
    } else {
        format!("'{}{}", letter, suffix)
    }
}

pub fn string_of_type(ty: &Type) -> String {
    match ty {
        Type::Int => "int".to_string(),
        Type::Bool => "bool".to_string(),
        Type::Str => "string".to_string(),
        Type::Var(v) => type_var_name(*v),
        Type::Fun(arg, ret) => {
            let left = match arg.as_ref() {
                Type::Fun(_, _) => format!("({})", string_of_type(arg)),
                _ => string_of_type(arg),
            };
            format!("{} -> {}", left, string_of_type(ret))
        }
        Type::List(elem) => {
            let inner = match elem.as_ref() {
                Type::Fun(_, _) | Type::Pair(_, _) => format!("({})", string_of_type(elem)),
                _ => string_of_type(elem),
            };
            format!("{} list", inner)
        }
        Type::Pair(left, right) => {
            format!("({}, {})", string_of_type(left), string_of_type(right))
        }
    }
}
