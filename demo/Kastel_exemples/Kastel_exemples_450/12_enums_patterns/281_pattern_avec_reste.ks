// Exemple 281 : Pattern avec reste
//
// Sortie attendue :
// commence par 9
// liste vide

func premier(l: List<int>) -> str {
    match l {
        [x, ..] => { return "commence par " + str(x); }
        _ => { return "liste vide"; }
    }
}
println(premier([9, 8, 7]));
println(premier([]));
