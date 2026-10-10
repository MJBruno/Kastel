// Exemple 291 : Match sur plusieurs types de valeurs
//
// Sortie attendue :
// un
// lettre a
// vrai
// rien
// autre

func decrire(x) -> str {
    match x {
        1 => { return "un"; }
        "a" => { return "lettre a"; }
        true => { return "vrai"; }
        None => { return "rien"; }
        _ => { return "autre"; }
    }
}
println(decrire(1));
println(decrire("a"));
println(decrire(true));
println(decrire(None));
println(decrire(3.5));
