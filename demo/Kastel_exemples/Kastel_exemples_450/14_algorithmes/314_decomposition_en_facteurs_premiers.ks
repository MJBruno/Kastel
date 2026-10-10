// Exemple 314 : Décomposition en facteurs premiers
//
// Sortie attendue :
// [2, 2, 2, 3, 3, 5]
// [97]
// [7, 11, 13]

func facteurs(n: int) -> List<int> {
    let r: List<int> = [];
    let d = 2;
    while n > 1 {
        while n % d == 0 {
            r.add(d);
            n = idiv(n, d);
        }
        d += 1;
    }
    return r;
}
println(facteurs(360));
println(facteurs(97));
println(facteurs(1001));
