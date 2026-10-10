// Exemple 384 : DateTime : écart entre deux dates
//
// Sortie attendue :
// 5097600.0
// 1416.0
// 59.0
// -5097600000

from std.datetime import DateTime;
let a = DateTime.from_ymd(2026, 1, 1).unwrap();
let b = DateTime.from_ymd(2026, 3, 1).unwrap();
println(b.difference_seconds(a));
println(b.difference_hours(a));
println(b.difference_minutes(a) / 60.0 / 24.0);
println(a.difference_millis(b));
