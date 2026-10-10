// Exemple 376 : std.testing : lancer une suite de tests
//
// Sortie attendue :
//   ok   addition
//   ok   texte
//   ok   division
// 3 passed, 0 failed
// true

import std.testing { assert_eq, run_tests };
func test_addition() {
    assert_eq(1 + 1, 2, "1 + 1");
}
func test_texte() {
    assert_eq("ka" + "stel", "kastel", "concat");
}
func test_division() {
    assert_eq(idiv(9, 2), 4, "division entiere");
}
let ok = run_tests([
    ("addition", test_addition),
    ("texte", test_texte),
    ("division", test_division)
]);
println(ok);
