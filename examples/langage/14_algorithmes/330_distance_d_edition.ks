// Exemple 330 : Distance d'édition
//
// Sortie attendue :
// 3
// 2
// 0

func distance(a: str, b: str) -> int {
    let n = a.size();
    let m = b.size();
    let prec: List<int> = [];
    for j in range(m + 1) {
        prec.add(j);
    }
    for i in range(1, n + 1) {
        let cour: List<int> = [i];
        for j in range(1, m + 1) {
            let cout = a[i - 1] == b[j - 1] ? 0 : 1;
            let v = min(min(prec[j] + 1, cour[j - 1] + 1), prec[j - 1] + cout);
            cour.add(v);
        }
        prec = cour;
    }
    return prec[m];
}
println(distance("kitten", "sitting"));
println(distance("lune", "lundi"));
println(distance("abc", "abc"));
