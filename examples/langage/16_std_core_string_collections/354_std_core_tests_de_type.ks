// Exemple 354 : std.core : tests de type
//
// Sortie attendue :
// true
// false
// true
// true
// true
// true
// true
// int
// list

import std.core;
println(core.is_int(3));
println(core.is_float(3));
println(core.is_number(3.5));
println(core.is_string("a"));
println(core.is_list([1]));
println(core.is_dict({ "a": 1 }));
println(core.is_none(None));
println(core.type_name(42));
println(core.type_name([1, 2]));
