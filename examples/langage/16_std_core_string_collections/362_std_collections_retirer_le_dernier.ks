// Exemple 362 : std.collections : retirer le dernier
//
// Sortie attendue :
// Some(3)
// [1, 2]
// None

import std.collections;
let l = [1, 2, 3];
println(collections.pop_opt(l));
println(l);
let vide: List<int> = [];
println(collections.pop_opt(vide));
