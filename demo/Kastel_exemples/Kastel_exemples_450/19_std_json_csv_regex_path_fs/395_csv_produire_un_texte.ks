// Exemple 395 : CSV : produire un texte
//
// Sortie attendue :
// nom,score
// Ana,12
// Bob,9
//

import std.csv;
let lignes = [["nom", "score"], ["Ana", 12], ["Bob", 9]];
println(csv.stringify(lignes, ",").unwrap());
