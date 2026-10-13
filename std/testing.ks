// std/testing.ks
// Mini framework de test : le runner est une bibliothèque.
// Les assertions usuelles (assert, assert_eq, assert_ne, assert_ok, ...) sont
// des natives globales ; seules les utilités de test restent ici.
//
// Usage :
//   import std.testing;
//   func test_addition() { assert_eq(2 + 2, 4); }
//   testing.run_tests([["addition", test_addition]]);

// Vérifie qu'une fonction sans argument déclenche bien une exception.
// Ce helper reste dans std.testing car il doit invoquer un callback Kastel ;
// toutes les assertions directes sont, elles, des natives globales.
export func assert_throws(action: func() -> dynamic, message: str) -> None {
    try {
        action();
    } catch (_) {
        return;
    }
    throw format("{} (aucune exception levee)", message);
}

export func run_tests(cases: List<Tuple<str, func() -> dynamic>>) -> bool {
    let passed = 0;
    let failed = 0;

    for entry in cases {
        let name = entry.get(0);
        let test_func = entry.get(1);

        try {
            test_func();
            passed = passed + 1;
            println(format("  ok   {}", name));
        } catch (error) {
            failed = failed + 1;
            println(format("  FAIL {} - {}", name, error));
        }
    }

    println(format("{} passed, {} failed", passed, failed));

    return failed == 0;
}
