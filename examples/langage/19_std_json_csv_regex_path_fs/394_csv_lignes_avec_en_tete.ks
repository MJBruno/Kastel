// Exemple 394 : CSV : lignes avec en-tête
//
// Sortie attendue :
// pain coute 1.2
// lait coute 0.9
// 2.10

import std.csv;
let texte = "produit;prix\npain;1.2\nlait;0.9";
let lignes = csv.parse_with_header(texte, ";").unwrap();
let total = 0.0;
for l in lignes {
    println("{} coute {}", l["produit"], l["prix"]);
    total += l["prix"].to_float();
}
println("{:.2f}", total);
