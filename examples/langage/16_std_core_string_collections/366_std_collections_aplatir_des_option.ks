// Exemple 366 : std.collections : aplatir des Option
//
// Sortie attendue :
// [1, 3, 5]

import std.collections;
let l = [Some(1), None, Some(3), None, Some(5)];
println(collections.flatten_options(l));
