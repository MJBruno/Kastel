// Exemple 381 : DateTime : créer une date
//
// Sortie attendue :
// 2024
// 3
// 15
// 5
// 2024-03-15 00:00:00

from std.datetime import DateTime;
let d = DateTime.from_ymd(2024, 3, 15).unwrap();
println(d.year());
println(d.month());
println(d.day());
println(d.weekday());
println(d.to_string());
