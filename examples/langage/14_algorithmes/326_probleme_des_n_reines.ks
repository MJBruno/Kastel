// Exemple 326 : Problème des N reines
//
// Sortie attendue :
// 2
// 4
// 92

func compter(n: int, ligne: int, cols: List<int>) -> int {
    if ligne == n {
        return 1;
    }
    let total = 0;
    for c in range(n) {
        let ok = true;
        for r in range(ligne) {
            let d = cols[r] - c;
            if d == 0 || d == ligne - r || d == r - ligne {
                ok = false;
                break;
            }
        }
        if ok {
            cols.add(c);
            total += compter(n, ligne + 1, cols);
            cols.pop();
        }
    }
    return total;
}
println(compter(4, 0, []));
println(compter(6, 0, []));
println(compter(8, 0, []));
