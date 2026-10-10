// Exemple 346 : std.math : interpolation et angles
//
// Sortie attendue :
// 12.5
// 100.0
// 3.1416
// 180.0

import std.math;
println(math.lerp(10.0, 20.0, 0.25));
println(math.lerp(0.0, 100.0, 1.0));
println("{:.4f}", math.to_radians(180.0));
println("{:.1f}", math.to_degrees(3.141592653589793));
