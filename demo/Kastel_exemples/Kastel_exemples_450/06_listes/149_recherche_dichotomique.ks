// Exemple 149 : Recherche dichotomique
//
// Sortie attendue :
// 3
// -1
// 6

func cherche(l, cible) {
    let bas = 0;
    let haut = l.size() - 1;
    while bas <= haut {
        let m = idiv(bas + haut, 2);
        if l[m] == cible {
            return m;
        } else if l[m] < cible {
            bas = m + 1;
        } else {
            haut = m - 1;
        }
    }
    return -1;
}
let l = [1, 3, 5, 7, 9, 11, 13];
println(cherche(l, 7));
println(cherche(l, 4));
println(cherche(l, 13));
