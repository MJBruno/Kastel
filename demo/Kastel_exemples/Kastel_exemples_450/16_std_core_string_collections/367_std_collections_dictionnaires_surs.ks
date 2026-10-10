// Exemple 367 : std.collections : dictionnaires sûrs
//
// Sortie attendue :
// Some(1)
// None
// Some(2)
// None
// {"a": 1}

import std.collections;
let d = { "a": 1, "b": 2 };
println(collections.try_get(d, "a"));
println(collections.try_get(d, "z"));
println(collections.try_remove(d, "b"));
println(collections.try_remove(d, "b"));
println(d);
