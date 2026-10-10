// Exemple 375 : std.testing : vérifier Ok et Err
//
// Sortie attendue :
// resultats conformes
// Ok attendu (Err inattendu: probleme)

import std.testing { assert_ok, assert_err };
assert_ok(Ok(1), "doit etre Ok");
assert_err(Err("x"), "doit etre Err");
println("resultats conformes");
try {
    assert_ok(Err("probleme"), "Ok attendu");
} catch (e) {
    println(e);
}
