// Exemple 280 : Pattern de liste vide ou non
//
// Sortie attendue :
// vide
// un seul : 7
// deux : 1 2
// plusieurs

func decrire(l: List<int>) -> str {
    match l {
        [] => { return "vide"; }
        [x] => { return "un seul : " + str(x); }
        [a, b] => { return "deux : " + str(a) + " " + str(b); }
        _ => { return "plusieurs"; }
    }
}
println(decrire([]));
println(decrire([7]));
println(decrire([1, 2]));
println(decrire([1, 2, 3]));
