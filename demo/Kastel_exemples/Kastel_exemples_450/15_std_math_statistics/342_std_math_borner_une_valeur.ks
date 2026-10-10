// Exemple 342 : std.math : borner une valeur
//
// Sortie attendue :
// 10
// 0
// 7
// 1.0
// 4
// pomme

import std.math { clamp, min_of, max_of };
println(clamp(15, 0, 10));
println(clamp(-3, 0, 10));
println(clamp(7, 0, 10));
println(clamp(2.5, 0.0, 1.0));
println(min_of(4, 9));
println(max_of("pomme", "poire"));
