// Exemple 386 : DateTime : dates invalides
//
// Sortie attendue :
// false
// true
// true
// true
// true

from std.datetime import DateTime, is_valid_date, validate_date;
println(is_valid_date(2024, 2, 30));
println(is_valid_date(2024, 2, 29));
println(DateTime.from_ymd(2023, 2, 29).is_err());
println(DateTime.from_ymdhms(2024, 1, 1, 25, 0, 0).is_err());
println(validate_date(2024, 13, 1).is_err());
