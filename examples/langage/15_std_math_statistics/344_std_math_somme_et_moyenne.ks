// Exemple 344 : std.math : somme et moyenne
//
// Sortie attendue :
// 10
// 0.75
// Some(5.0)
// None

import std.math;
println(math.sum([1, 2, 3, 4], 0));
println(math.sum([0.5, 0.25], 0.0));
println(math.average([2.0, 4.0, 9.0]));
let vide: List<float> = [];
println(math.average(vide));
