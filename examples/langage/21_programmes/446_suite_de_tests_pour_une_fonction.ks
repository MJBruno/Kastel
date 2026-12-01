// Exemple 446 : Suite de tests pour une fonction
//
// Sortie attendue :
//   ok   palindromes
//   ok   inverse
//   FAIL faux - doit echouer (attendu ab, obtenu ba)
// 2 passed, 1 failed
// succes global : false

from std.testing import assert_eq, assert_true, run_tests;
func est_palindrome(s: str) -> bool {
    return s == s.reverse();
}
func inverse(s: str) -> str {
    return s.reverse();
}
func test_palindromes() {
    assert_true(est_palindrome("radar"), "radar");
    assert_true(est_palindrome(""), "vide");
    assert_true(!est_palindrome("kastel"), "kastel");
}
func test_inverse() {
    assert_eq(inverse("abc"), "cba", "abc");
    assert_eq(inverse(""), "", "chaine vide");
}
func test_volontairement_faux() {
    assert_eq(inverse("ab"), "ab", "doit echouer");
}
let ok = run_tests([
    ("palindromes", test_palindromes),
    ("inverse", test_inverse),
    ("faux", test_volontairement_faux)
]);
println("succes global : {}", ok);
