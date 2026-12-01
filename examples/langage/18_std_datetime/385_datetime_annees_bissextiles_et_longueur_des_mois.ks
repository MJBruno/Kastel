// Exemple 385 : DateTime : années bissextiles et longueur des mois
//
// Sortie attendue :
// 1900 : false
// 2000 : true
// 2023 : false
// 2024 : true
// 29
// 28
// 30
// 31

from std.datetime import days_in_month, is_gregorian_leap_year;
for a in [1900, 2000, 2023, 2024] {
    println("{} : {}", a, is_gregorian_leap_year(a));
}
println(days_in_month(2024, 2));
println(days_in_month(2023, 2));
println(days_in_month(2024, 4));
println(days_in_month(2024, 12));
