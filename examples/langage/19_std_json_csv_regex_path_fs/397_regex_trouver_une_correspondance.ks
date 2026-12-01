// Exemple 397 : Regex : trouver une correspondance
//
// Sortie attendue :
// 4521 entre 9 et 13
// None

import std.regex;
let m = regex.find("[0-9]+", "commande 4521 livree").unwrap();
match m {
    Some(r) => println("{} entre {} et {}", r.text, r.start, r.end),
    None => println("rien"),
}
println(regex.find("[0-9]+", "aucun chiffre").unwrap());
