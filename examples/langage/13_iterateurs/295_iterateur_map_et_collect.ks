// Exemple 295 : Itérateur : map et collect
//
// Sortie attendue :
// [1, 4, 9, 16]

let r = [1, 2, 3, 4].iter().map(x => x * x).collect();
println(r);
