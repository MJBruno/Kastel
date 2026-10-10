// Exemple 361 : std.collections : accès sûrs
//
// Sortie attendue :
// Some(10)
// Some(30)
// Some(20)
// None
// Some(2)
// None

import std.collections;
let l = [10, 20, 30];
println(collections.first_opt(l));
println(collections.last_opt(l));
println(collections.get_opt(l, 1));
println(collections.get_opt(l, 5));
println(collections.index_of_opt(l, 30));
let vide: List<int> = [];
println(collections.first_opt(vide));
