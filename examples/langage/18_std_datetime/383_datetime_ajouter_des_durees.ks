// Exemple 383 : DateTime : ajouter des durées
//
// Sortie attendue :
// 2024-02-28 00:00:00
// 2024-03-01 00:00:00
// 2024-01-31 00:00:00
// 2024-02-28 12:00:00
// 2024-02-27 01:30:00

from std.datetime import DateTime;
let d = DateTime.from_ymd(2024, 2, 27).unwrap();
println(d.add_days(1).to_string());
println(d.add_days(3).to_string());
println(d.add_days(-27).to_string());
println(d.add_hours(36).to_string());
println(d.add_minutes(90).to_string());
