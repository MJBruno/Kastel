// Exemple 444 : Agenda avec dates
//
// Sortie attendue :
// reunion    2026-12-28
// livraison  2026-12-31
// bilan      2027-01-04
// vacances   2027-01-11

from std.datetime import DateTime;
let debut = DateTime.from_ymd(2026, 12, 28).unwrap();
let evenements = [("reunion", 0), ("livraison", 3), ("bilan", 7), ("vacances", 14)];
for e in evenements {
    let d = debut.add_days(e[1]);
    println("{:<10} {}", e[0], d.to_string().substring(0, 10));
}
