// Exemple 186 : Match sur un Option
//
// Sortie attendue :
// valeur 3
// rien

func decrire(o: Option<int>) -> str {
    match o {
        Some(n) => { return format("valeur {}", n); }
        None => { return "rien"; }
    }
}
println(decrire(Some(3)));
println(decrire(None));
