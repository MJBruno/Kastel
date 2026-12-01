// Exemple 129 : Sous-liste avec slice
//
// Sortie attendue :
// [20, 30, 40]
// [10, 20]
// [50, 60]
// [50, 60]

let l = [10, 20, 30, 40, 50, 60];
println(l.slice(1, 4));
println(l.slice(0, 2));
println(l.slice(4, 6));
println(l.slice(-2, 6));
