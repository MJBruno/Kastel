// Exemple 387 : DateTime : timestamps
//
// Sortie attendue :
// 1970-01-01 00:00:00
// 4
// 1971-01-01 00:00:00
// 31536000
// 365

from std.datetime import DateTime;
let epoque = DateTime.from_timestamp(0);
println(epoque.to_string());
println(epoque.weekday());
let d = DateTime.from_timestamp(86400 * 365);
println(d.to_string());
println(d.timestamp());
println(d.days_since_epoch());
