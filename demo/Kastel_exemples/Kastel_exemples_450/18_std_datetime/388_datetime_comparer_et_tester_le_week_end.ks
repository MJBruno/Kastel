// Exemple 388 : DateTime : comparer et tester le week-end
//
// Sortie attendue :
// true
// false
// -1
// 1
// true
// true

from std.datetime import DateTime;
let samedi = DateTime.from_ymd(2026, 10, 10).unwrap();
let lundi = DateTime.from_ymd(2026, 10, 12).unwrap();
println(samedi.is_weekend());
println(lundi.is_weekend());
println(samedi.compare(lundi));
println(lundi.compare(samedi));
println(samedi == samedi.add_days(0));
println(samedi < lundi);
