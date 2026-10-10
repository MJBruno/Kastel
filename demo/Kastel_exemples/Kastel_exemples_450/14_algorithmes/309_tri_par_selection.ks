// Exemple 309 : Tri par sélection
//
// Sortie attendue :
// [10, 13, 14, 29, 37]

func tri_selection(l: List<int>) {
    let n = l.size();
    for i in range(n) {
        let m = i;
        for j in range(i + 1, n) {
            if l[j] < l[m] {
                m = j;
            }
        }
        let t = l[i];
        l[i] = l[m];
        l[m] = t;
    }
}
let l = [29, 10, 14, 37, 13];
tri_selection(l);
println(l);
