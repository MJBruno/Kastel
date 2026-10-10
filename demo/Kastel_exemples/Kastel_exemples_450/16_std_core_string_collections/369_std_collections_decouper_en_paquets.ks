// Exemple 369 : std.collections : découper en paquets
//
// Sortie attendue :
// Ok([[1, 2, 3], [4, 5, 6], [7]])
// true

import std.collections;
println(collections.chunks([1, 2, 3, 4, 5, 6, 7], 3));
println(collections.chunks([1, 2, 3], 0).is_err());
