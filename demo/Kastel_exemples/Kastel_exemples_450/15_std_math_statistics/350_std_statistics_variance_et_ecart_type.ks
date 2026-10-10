// Exemple 350 : std.statistics : variance et écart-type
//
// Sortie attendue :
// Some(4.0)
// Some(2.0)
// 4.5714
// 2.1381

import std.statistics;
let d = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
println(statistics.variance_population(d));
println(statistics.stdev_population(d));
println("{:.4f}", statistics.variance_sample(d).unwrap());
println("{:.4f}", statistics.stdev_sample(d).unwrap());
