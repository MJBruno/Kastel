// Exemple 351 : std.statistics : étendue et percentiles
//
// Sortie attendue :
// Some(40.0)
// Some(10.0)
// Some(30.0)
// Some(50.0)

import std.statistics;
let d = [10.0, 20.0, 30.0, 40.0, 50.0];
println(statistics.range_of(d));
println(statistics.percentile(d, 0.0));
println(statistics.percentile(d, 50.0));
println(statistics.percentile(d, 100.0));
