// Exemple 143 : Matrice de nombres
//
// Sortie attendue :
// 6
// [100, 2, 3]
// 114

let m = [[1, 2, 3], [4, 5, 6], [7, 8, 9]];
println(m[1][2]);
m[0][0] = 100;
println(m[0]);
let diag = 0;
for i in range(3) {
    diag += m[i][i];
}
println(diag);
