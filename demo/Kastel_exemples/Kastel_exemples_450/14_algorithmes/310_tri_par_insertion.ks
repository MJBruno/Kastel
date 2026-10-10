// Exemple 310 : Tri par insertion
//
// Sortie attendue :
// [5, 6, 11, 12, 13]

func tri_insertion(l: List<int>) {
    for i in range(1, l.size()) {
        let cle = l[i];
        let j = i - 1;
        while j >= 0 && l[j] > cle {
            l[j + 1] = l[j];
            j -= 1;
        }
        l[j + 1] = cle;
    }
}
let l = [12, 11, 13, 5, 6];
tri_insertion(l);
println(l);
