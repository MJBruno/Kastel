// Exemple 349 : std.statistics : mode
//
// Sortie attendue :
// Some(3)
// Some(b)

import std.statistics;
println(statistics.mode([1, 2, 2, 3, 3, 3, 4]));
println(statistics.mode(["a", "b", "b"]));
