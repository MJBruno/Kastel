// Exemple 110 : Retourner plusieurs valeurs avec un tuple
//
// Sortie attendue :
// (1, 9)
// min = 1, max = 9

func min_max(xs: List<int>) -> Tuple<int, int> {
    let lo = xs[0];
    let hi = xs[0];
    for x in xs {
        if x < lo {
            lo = x;
        }
        if x > hi {
            hi = x;
        }
    }
    return (lo, hi);
}
let r = min_max([5, 3, 9, 1, 7]);
println(r);
println("min = {}, max = {}", r[0], r[1]);
