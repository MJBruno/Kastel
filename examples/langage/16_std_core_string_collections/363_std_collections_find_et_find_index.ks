// Exemple 363 : std.collections : find et find_index
//
// Sortie attendue :
// Some(12)
// None
// Some(1)

import std.collections;
let l = [3, 8, 12, 5, 20];
println(collections.find(l, x => x > 10));
println(collections.find(l, x => x > 100));
println(collections.find_index(l, x => x % 2 == 0));
