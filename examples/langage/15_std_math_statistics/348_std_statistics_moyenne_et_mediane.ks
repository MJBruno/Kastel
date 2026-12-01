// Exemple 348 : std.statistics : moyenne et médiane
//
// Sortie attendue :
// Some(13.0)
// Some(12.0)
// Some(2.5)

import std.statistics;
let notes = [12.0, 15.0, 9.0, 18.0, 11.0];
println(statistics.mean(notes));
println(statistics.median(notes));
println(statistics.median([1.0, 2.0, 3.0, 4.0]));
