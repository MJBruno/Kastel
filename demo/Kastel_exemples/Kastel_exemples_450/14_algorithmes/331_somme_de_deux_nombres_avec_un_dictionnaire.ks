// Exemple 331 : Somme de deux nombres avec un dictionnaire
//
// Sortie attendue :
// Some((0, 1))
// Some((1, 2))
// None

func deux_sommes(l: List<int>, cible: int) -> Option<Tuple<int, int>> {
    let vus = {};
    for i in range(l.size()) {
        let complement = cible - l[i];
        if vus.contains(complement) {
            return Some((vus[complement], i));
        }
        vus[l[i]] = i;
    }
    return None;
}
println(deux_sommes([2, 7, 11, 15], 9));
println(deux_sommes([3, 2, 4], 6));
println(deux_sommes([1, 2], 10));
