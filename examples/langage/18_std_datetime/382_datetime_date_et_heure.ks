// Exemple 382 : DateTime : date et heure
//
// Sortie attendue :
// 2026-10-10 14:30:45
// 2026-10-10T14:30:45.000
// 14
// 30
// 45

from std.datetime import DateTime;
let d = DateTime.from_ymdhms(2026, 10, 10, 14, 30, 45).unwrap();
println(d.to_string());
println(d.to_iso_string());
println(d.hour());
println(d.minute());
println(d.second());
