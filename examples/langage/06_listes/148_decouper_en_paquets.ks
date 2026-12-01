// Exemple 148 : Découper en paquets
//
// Sortie attendue :
// [[1, 2, 3], [4, 5, 6], [7]]

func paquets(l, taille) {
    let res = [];
    let i = 0;
    while i < l.size() {
        res.add(l.slice(i, i + taille));
        i += taille;
    }
    return res;
}
println(paquets([1, 2, 3, 4, 5, 6, 7], 3));
