// Exemple 118 : Liste de paramètres variable
//
// Sortie attendue :
// 0
// 1
// 10

func somme_tous(valeurs: List<int>) -> int {
    let t = 0;
    for v in valeurs {
        t += v;
    }
    return t;
}
println(somme_tous([]));
println(somme_tous([1]));
println(somme_tous([1, 2, 3, 4]));
