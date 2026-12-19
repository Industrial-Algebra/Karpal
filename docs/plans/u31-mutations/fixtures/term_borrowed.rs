use karpal_verify::Term;

fn main() {
    // Borrow the field instead of moving out of an owned Term.
    let borrowed = Term::var("x");
    if let Term::Var(name) = &borrowed {
        println!("{name}");
    }
    // Clone only the borrowed field.
    if let Term::Var(ref name) = Term::var("x") {
        println!("{}", name.clone());
    }
    // Move the field out with std::mem::take on a mutable binding.
    let mut owned = Term::var("x");
    if let Term::Var(name) = &mut owned {
        println!("{}", std::mem::take(name));
    }
}
