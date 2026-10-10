// Exemple 340 : std.math : fonctions sûres
//
// Sortie attendue :
// racine = 7.0
// erreur detectee
// Ok(2.25)
// true
// Ok(3)
// true

import std.math;
match math.safe_sqrt(49.0) {
    Ok(v) => println("racine = {}", v),
    Err(m) => println("erreur : {}", m),
}
match math.safe_sqrt(-4.0) {
    Ok(v) => println("racine = {}", v),
    Err(m) => println("erreur detectee"),
}
println(math.safe_div(9.0, 4.0));
println(math.safe_div(1.0, 0.0).is_err());
println(math.safe_idiv(17, 5));
println(math.safe_idiv(1, 0).is_err());
