// Exemple 042 : Mettre la première lettre en majuscule
//
// Sortie attendue :
// Kastel
// A

func capitaliser(s) {
    if s.is_empty() {
        return s;
    }
    return s.substring(0, 1).upper() + s.substring(1, s.size() - 1).lower();
}
println(capitaliser("kASTEL"));
println(capitaliser("a"));
