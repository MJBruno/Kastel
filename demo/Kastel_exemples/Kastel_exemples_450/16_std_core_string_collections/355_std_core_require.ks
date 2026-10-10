// Exemple 355 : std.core : require
//
// Sortie attendue :
// premiere verification passee
// require a leve une erreur

import std.core;
core.require(1 + 1 == 2, "arithmetique");
println("premiere verification passee");
try {
    core.require(false, "condition fausse");
    println("jamais");
} catch (e) {
    println("require a leve une erreur");
}
