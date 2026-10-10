// Exemple 359 : std.string : analyse de nombres
//
// Sortie attendue :
// Ok(123)
// true
// Ok(3.5)
// true

import std.string;
println(string.parse_int("123"));
println(string.parse_int("12x").is_err());
println(string.parse_float("3.5"));
println(string.parse_float("abc").is_err());
