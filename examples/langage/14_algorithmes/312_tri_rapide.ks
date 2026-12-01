// Exemple 312 : Tri rapide
//
// Sortie attendue :
// [1, 3, 5, 7, 8, 9, 10]

func tri_rapide(l: List<int>) -> List<int> {
    if l.size() <= 1 {
        return l;
    }
    let pivot = l[0];
    let petits: List<int> = [];
    let grands: List<int> = [];
    for i in range(1, l.size()) {
        if l[i] < pivot {
            petits.add(l[i]);
        } else {
            grands.add(l[i]);
        }
    }
    let r = tri_rapide(petits);
    r.add(pivot);
    for x in tri_rapide(grands) {
        r.add(x);
    }
    return r;
}
println(tri_rapide([10, 7, 8, 9, 1, 5, 3]));
