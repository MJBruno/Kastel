// Exemple 126 : Supprimer des éléments
//
// Sortie attendue :
// true
// [5, 6, 8, 9]
// false
// 5
// [6, 8, 9]
// 9
// [6, 8]

let l = [5, 6, 7, 8, 9];
println(l.remove(7));
println(l);
println(l.remove(100));
let x = l.remove_at(0);
println(x);
println(l);
println(l.pop());
println(l);
