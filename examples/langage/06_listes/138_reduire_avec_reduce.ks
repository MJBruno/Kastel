// Exemple 138 : Réduire avec reduce
//
// Sortie attendue :
// 15
// 120
// 6

let l = [4, 5, 6];
println(l.reduce((a, b) => a + b, 0));
println(l.reduce((a, b) => a * b, 1));
println(l.reduce((m, x) => x > m ? x : m, 0));
