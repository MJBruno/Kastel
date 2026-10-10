// Exemple 372 : std.testing : assertion qui échoue
//
// Sortie attendue :
// multiplication (attendu 7, obtenu 6)

import std.testing { assert_eq };
try {
    assert_eq(2 * 3, 7, "multiplication");
} catch (e) {
    println(e);
}
