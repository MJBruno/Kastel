// Exemple 365 : std.collections : partition
//
// Sortie attendue :
// [2, 4, 6]
// [1, 3, 5]

import std.collections;
let p = collections.partition([1, 2, 3, 4, 5, 6], x => x % 2 == 0);
println(p.matched);
println(p.rejected);
