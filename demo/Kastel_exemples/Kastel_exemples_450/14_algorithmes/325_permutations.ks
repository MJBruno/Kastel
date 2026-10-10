// Exemple 325 : Permutations
//
// Sortie attendue :
// 6
// 123
// 132
// 213
// 231
// 312
// 321

func permutations(l: List<int>) -> List<List<int>> {
    if l.size() <= 1 {
        return [l];
    }
    let r: List<List<int>> = [];
    for i in range(l.size()) {
        let reste = l.copy();
        let x = reste.remove_at(i);
        for p in permutations(reste) {
            let q = [x];
            for y in p {
                q.add(y);
            }
            r.add(q);
        }
    }
    return r;
}
let r = permutations([1, 2, 3]);
println(r.size());
for p in r {
    println(p.join(""));
}
