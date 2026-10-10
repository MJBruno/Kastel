// Exemple 086 : Match inclusif
//
// Sortie attendue :
// echec
// reussi
// excellent
// invalide

func niveau(score) {
    match score {
        0..=49 => { return "echec"; }
        50..=79 => { return "reussi"; }
        80..=100 => { return "excellent"; }
        _ => { return "invalide"; }
    }
}
println(niveau(49));
println(niveau(50));
println(niveau(100));
println(niveau(101));
