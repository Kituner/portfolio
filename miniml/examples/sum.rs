use mylanguage::{eval_program, infer_program};

fn main() -> Result<(), mylanguage::Error> {
    let source = "let rec sum = fun xs -> match xs with
        [] -> 0 | x::rest -> x + sum rest in sum [2; 3; 5];;";
    println!("type = {:?}", infer_program(source)?);
    println!("value = {:?}", eval_program(source)?);
    Ok(())
}
