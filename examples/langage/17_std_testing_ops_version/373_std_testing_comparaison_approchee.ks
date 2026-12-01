// Exemple 373 : std.testing : comparaison approchée
//
// Sortie attendue :
// ok
// echec attendu

import std.testing { assert_almost_eq };
assert_almost_eq(0.1 + 0.2, 0.3, 0.000001, "flottants");
println("ok");
try {
    assert_almost_eq(1.0, 1.5, 0.1, "trop loin");
} catch (e) {
    println("echec attendu");
}
