// Exemple 353 : std.statistics : régression linéaire
//
// Sortie attendue :
// pente = 2.00
// ordonnee = 1.00
// prediction pour 10 : 21.00

import std.statistics;
let xs = [1.0, 2.0, 3.0, 4.0];
let ys = [3.0, 5.0, 7.0, 9.0];
match statistics.linear_regression(xs, ys) {
    Ok(r) => {
        println("pente = {:.2f}", r.slope);
        println("ordonnee = {:.2f}", r.intercept);
        println("prediction pour 10 : {:.2f}", r.slope * 10.0 + r.intercept);
    }
    Err(m) => println("erreur"),
}
