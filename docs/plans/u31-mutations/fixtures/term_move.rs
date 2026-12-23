use karpal_verify::Term;

fn main() {
    if let Term::Var(name) = Term::var("x") {
        println!("{name}");
    }
}
