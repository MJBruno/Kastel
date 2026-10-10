// Exemple 297 : Itérateur : take et skip
//
// Sortie attendue :
// [1, 2, 3]
// [6, 7, 8]
// [3, 4, 5]

let l = [1, 2, 3, 4, 5, 6, 7, 8];
println(l.iter().take(3).collect());
println(l.iter().skip(5).collect());
println(l.iter().skip(2).take(3).collect());
