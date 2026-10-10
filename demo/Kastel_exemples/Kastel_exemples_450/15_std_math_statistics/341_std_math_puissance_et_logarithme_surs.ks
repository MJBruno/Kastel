// Exemple 341 : std.math : puissance et logarithme sûrs
//
// Sortie attendue :
// Ok(65536)
// Ok(1000000000000000000)
// true
// true
// 3.000

from std.math import safe_pow, safe_log, safe_log10;
println(safe_pow(2, 16));
println(safe_pow(10, 18));
println(safe_pow(10, 19).is_err());
println(safe_log(0.0).is_err());
println("{:.3f}", safe_log10(1000.0).unwrap());
