// Exemple 172 : Opérations sur les ensembles
//
// Sortie attendue :
// 5
// [3, 4]
// [1, 2]
// 3

let a = Set(1, 2, 3, 4);
let b = Set(3, 4, 5);
println(a.union(b).size());
println(a.intersection(b).to_list());
println(a.difference(b).to_list());
println(a.symmetric_difference(b).size());
