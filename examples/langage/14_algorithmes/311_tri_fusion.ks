// Exemple 311 : Tri fusion
//
// Sortie attendue :
// [3, 9, 10, 27, 38, 43, 82]

func fusionner(a: List<int>, b: List<int>) -> List<int> {
    let r: List<int> = [];
    let i = 0;
    let j = 0;
    while i < a.size() && j < b.size() {
        if a[i] <= b[j] {
            r.add(a[i]);
            i += 1;
        } else {
            r.add(b[j]);
            j += 1;
        }
    }
    while i < a.size() { r.add(a[i]); i += 1; }
    while j < b.size() { r.add(b[j]); j += 1; }
    return r;
}
func tri_fusion(l: List<int>) -> List<int> {
    if l.size() <= 1 {
        return l;
    }
    let milieu = idiv(l.size(), 2);
    return fusionner(tri_fusion(l.slice(0, milieu)), tri_fusion(l.slice(milieu, l.size())));
}
println(tri_fusion([38, 27, 43, 3, 9, 82, 10]));
