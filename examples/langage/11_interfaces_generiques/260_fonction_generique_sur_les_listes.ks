// Exemple 260 : Fonction générique sur les listes
//
// Sortie attendue :
// 3
// b
// ["ab", "ab", "ab"]
// [7, 7]

func dernier<T>(xs: List<T>) -> T {
    return xs[xs.size() - 1];
}

func repeter<T>(x: T, n: int) -> List<T> {
    let r: List<T> = [];
    for i in range(n) {
        r.add(x);
    }
    return r;
}
println(dernier([1, 2, 3]));
println(dernier(["a", "b"]));
println(repeter("ab", 3));
println(repeter(7, 2));
