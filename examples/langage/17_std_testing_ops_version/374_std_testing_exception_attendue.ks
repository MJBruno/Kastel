// Exemple 374 : std.testing : exception attendue
//
// Sortie attendue :
// premier cas ok
// reussit ne leve rien (aucune exception levee)

import std.testing { assert_throws };
func echoue() {
    throw "boom";
}
func reussit() {
    return 1;
}
assert_throws(echoue, "echoue doit lever");
println("premier cas ok");
try {
    assert_throws(reussit, "reussit ne leve rien");
} catch (e) {
    println(e);
}
