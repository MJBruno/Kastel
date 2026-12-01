// Exemple 377 : std.testing : suite avec un échec
//
// Sortie attendue :
//   ok   ok
//   FAIL ko - reste faux (attendu 2, obtenu 1)
// 1 passed, 1 failed
// false

import std.testing { assert_eq, run_tests };
func test_ok() {
    assert_eq(10 % 3, 1, "reste");
}
func test_ko() {
    assert_eq(10 % 3, 2, "reste faux");
}
let ok = run_tests([("ok", test_ok), ("ko", test_ko)]);
println(ok);
