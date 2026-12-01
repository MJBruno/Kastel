// Exemple 324 : Sous-ensembles d'une liste
//
// Sortie attendue :
// 8
// [[], [1], [2], [1, 2], [3], [1, 3], [2, 3], [1, 2, 3]]

func sous_ensembles(l: List<int>) -> List<List<int>> {
    let r: List<List<int>> = [];
    r.add([]);
    for x in l {
        let nouveaux: List<List<int>> = [];
        for s in r {
            let c = s.copy();
            c.add(x);
            nouveaux.add(c);
        }
        for s in nouveaux {
            r.add(s);
        }
    }
    return r;
}
let r = sous_ensembles([1, 2, 3]);
println(r.size());
println(r);
