// Exemple 098 : Récursion : somme d'une liste
//
// Sortie attendue :
// 108

func somme(xs: List<int>, i: int) -> int {
    if i >= xs.size() {
        return 0;
    }
    return xs[i] + somme(xs, i + 1);
}
println(somme([4, 8, 15, 16, 23, 42], 0));
