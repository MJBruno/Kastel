// Exemple 261 : Fonction générique avec fonction en paramètre
//
// Sortie attendue :
// [1, 4, 9]
// ["n1", "n2", "n3"]

func transformer<T, U>(xs: List<T>, f: func(T) -> U) -> List<U> {
    let r: List<U> = [];
    for x in xs {
        r.add(f(x));
    }
    return r;
}
func carre(n: int) -> int { return n * n; }
func texte(n: int) -> str { return "n" + str(n); }
println(transformer([1, 2, 3], carre));
println(transformer([1, 2, 3], texte));
