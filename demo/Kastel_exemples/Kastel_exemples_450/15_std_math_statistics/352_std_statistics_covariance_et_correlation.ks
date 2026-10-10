// Exemple 352 : std.statistics : covariance et corrélation
//
// Sortie attendue :
// Ok(5.0)
// 1.0000
// true

import std.statistics;
let xs = [1.0, 2.0, 3.0, 4.0, 5.0];
let ys = [2.0, 4.0, 6.0, 8.0, 10.0];
println(statistics.covariance(xs, ys));
println("{:.4f}", statistics.correlation(xs, ys).unwrap());
println(statistics.correlation(xs, [1.0, 2.0]).is_err());
