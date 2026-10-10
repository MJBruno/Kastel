// Exemple 343 : std.math : minimum et maximum d'une liste
//
// Sortie attendue :
// Some(1)
// Some(9)
// Some(z)
// None

import std.math;
println(math.min_list([4, 8, 1, 9]));
println(math.max_list([4, 8, 1, 9]));
println(math.max_list(["b", "z", "a"]));
let vide: List<int> = [];
println(math.min_list(vide));
