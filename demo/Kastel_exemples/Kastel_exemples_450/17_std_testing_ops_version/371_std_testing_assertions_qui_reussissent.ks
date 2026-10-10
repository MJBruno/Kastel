// Exemple 371 : std.testing : assertions qui réussissent
//
// Sortie attendue :
// toutes les assertions sont passees

import std.testing { assert_true, assert_false, assert_eq, assert_not_eq };
assert_true(3 > 2, "3 > 2");
assert_false(3 < 2, "3 < 2");
assert_eq(2 + 2, 4, "addition");
assert_eq("a" + "b", "ab", "concatenation");
assert_not_eq(1, 2, "different");
println("toutes les assertions sont passees");
