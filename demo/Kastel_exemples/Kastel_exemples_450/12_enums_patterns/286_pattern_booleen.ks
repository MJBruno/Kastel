// Exemple 286 : Pattern booléen
//
// Sortie attendue :
// les deux
// seulement b
// aucun

func decrire(a: bool, b: bool) -> str {
    match (a, b) {
        (true, true) => { return "les deux"; }
        (true, false) => { return "seulement a"; }
        (false, true) => { return "seulement b"; }
        (false, false) => { return "aucun"; }
    }
}
println(decrire(true, true));
println(decrire(false, true));
println(decrire(false, false));
