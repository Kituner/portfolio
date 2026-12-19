use mylanguage::{Type, Value, eval_program, infer_program};

#[test]
fn sum_list() {
    let src = "let rec sum = fun xs -> match xs with [] -> 0 | x::rest -> x + sum rest in sum [2; 3; 5];;";
    assert_eq!(infer_program(src).unwrap(), Type::Int);
    assert_eq!(eval_program(src).unwrap(), Value::Int(10));
}

#[test]
fn reuse_identity_at_two_types() {
    let src = "let id = fun x -> x in if id true then id 42 else 0;;";
    assert_eq!(infer_program(src).unwrap(), Type::Int);
    assert_eq!(eval_program(src).unwrap(), Value::Int(42));
}

#[test]
fn reject_mixed_list() {
    assert!(infer_program("[2; false];;").is_err());
}
