// Exemple 393 : CSV : analyser un texte
//
// Sortie attendue :
// 3
// ["nom", "age"]
// Bob

import std.csv;
let texte = "nom,age\nAna,31\nBob,25";
let lignes = csv.parse_default(texte).unwrap();
println(lignes.size());
println(lignes[0]);
println(lignes[2][0]);
