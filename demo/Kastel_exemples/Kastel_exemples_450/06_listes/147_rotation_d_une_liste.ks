// Exemple 147 : Rotation d'une liste
//
// Sortie attendue :
// [3, 4, 5, 1, 2]
// [1, 2, 3, 4, 5]

func rotation(l, k) {
    let n = l.size();
    let r = [];
    for i in range(n) {
        r.add(l[(i + k) % n]);
    }
    return r;
}
println(rotation([1, 2, 3, 4, 5], 2));
println(rotation([1, 2, 3, 4, 5], 0));
