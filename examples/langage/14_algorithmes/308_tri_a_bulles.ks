// Exemple 308 : Tri à bulles
//
// Sortie attendue :
// [11, 12, 22, 25, 34, 64, 90]

func tri_bulles(l: List<int>) {
    let n = l.size();
    for i in range(n) {
        for j in range(n - i - 1) {
            if l[j] > l[j + 1] {
                let t = l[j];
                l[j] = l[j + 1];
                l[j + 1] = t;
            }
        }
    }
}
let l = [64, 34, 25, 12, 22, 11, 90];
tri_bulles(l);
println(l);
