// Exemple 293 : Itérateur sur une liste
//
// Sortie attendue :
// true
// 10
// 20
// 30
// false

let it = [10, 20, 30].iter();
println(it.has_next());
println(it.next());
println(it.next());
println(it.next());
println(it.has_next());
