pub mod ast;
pub mod eval;
pub mod infer;
pub mod lexer;
pub mod parser;
pub mod types;

pub use ast::{BinOp, BoolOp, Expr, Pattern, Program, TopLevel};
pub use eval::{Value, eval_program};
pub use infer::{Scheme, Subst, TypeEnv, alpha_eq, infer_program, subst_type, unify};
pub use parser::{parse_programs, parse_type_text};
pub use types::Type;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub message: String,
}

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
