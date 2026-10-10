// Exemple 144 : Transposée d'une matrice
//
// Sortie attendue :
// [[1, 4], [2, 5], [3, 6]]

let m = [[1, 2, 3], [4, 5, 6]];
let t = [];
for j in range(3) {
    let ligne = [];
    for i in range(2) {
        ligne.add(m[i][j]);
    }
    t.add(ligne);
}
println(t);
