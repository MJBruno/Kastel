// Exemple 396 : Regex : tester un motif
//
// Sortie attendue :
// Ok(true)
// Ok(false)
// Ok(true)
// true

import std.regex;
println(regex.is_match("[0-9]+", "abc123"));
println(regex.is_match("^[a-z]+$", "abc123"));
println(regex.is_match("^[a-z]+$", "abc"));
println(regex.is_match("(", "x").is_err());
