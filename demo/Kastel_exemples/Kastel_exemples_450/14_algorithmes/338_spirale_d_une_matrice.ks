// Exemple 338 : Spirale d'une matrice
//
// Sortie attendue :
// [1, 2, 3, 6, 9, 8, 7, 4, 5]

func spirale(m: List<List<int>>) -> List<int> {
    let r: List<int> = [];
    let haut = 0;
    let bas = m.size() - 1;
    let gauche = 0;
    let droite = m[0].size() - 1;
    while haut <= bas && gauche <= droite {
        for j in range(gauche, droite + 1) { r.add(m[haut][j]); }
        haut += 1;
        for i in range(haut, bas + 1) { r.add(m[i][droite]); }
        droite -= 1;
        if haut <= bas {
            for j in range(droite, gauche - 1, -1) { r.add(m[bas][j]); }
            bas -= 1;
        }
        if gauche <= droite {
            for i in range(bas, haut - 1, -1) { r.add(m[i][gauche]); }
            gauche += 1;
        }
    }
    return r;
}
println(spirale([[1, 2, 3], [4, 5, 6], [7, 8, 9]]));
