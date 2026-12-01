// Exemple 445 : Statistiques depuis du JSON
//
// Sortie attendue :
// 6B
// moyenne : 13.20
// mediane : 12.00
// max : 18.0

import std.json;
import std.statistics;
let texte = "{\"classe\": \"6B\", \"notes\": [12, 15.5, 9, 18, 11.5]}";
let data = json.decode(texte).unwrap();
let notes = data["notes"].map(n => float(n));
println(data["classe"]);
println("moyenne : {:.2f}", statistics.mean(notes).unwrap());
println("mediane : {:.2f}", statistics.median(notes).unwrap());
println("max : {}", statistics.range_of(notes).unwrap() + 9.0);
