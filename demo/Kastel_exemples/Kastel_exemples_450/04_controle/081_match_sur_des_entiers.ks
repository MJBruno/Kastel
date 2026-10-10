// Exemple 081 : Match sur des entiers
//
// Sortie attendue :
// lundi
// mercredi
// autre

func jour(n) {
    match n {
        1 => { return "lundi"; }
        2 => { return "mardi"; }
        3 => { return "mercredi"; }
        _ => { return "autre"; }
    }
}
println(jour(1));
println(jour(3));
println(jour(9));
