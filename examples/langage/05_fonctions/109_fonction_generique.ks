// Exemple 109 : Fonction générique
//
// Sortie attendue :
// 9
// a
// ("un", 1)

func premier<T>(xs: List<T>) -> T {
    return xs[0];
}

func echange<A, B>(p: Tuple<A, B>) -> Tuple<B, A> {
    return (p[1], p[0]);
}
println(premier([9, 8, 7]));
println(premier(["a", "b"]));
println(echange((1, "un")));
