// Exemple 360 : std.string : recherche
//
// Sortie attendue :
// Some(1)
// Some(3)
// None
// Some(b)
// None
// 2
// true

import std.string;
println(string.find("banane", "an"));
println(string.find_last("banane", "an"));
println(string.find("banane", "z"));
println(string.char_at_opt("abc", 1));
println(string.char_at_opt("abc", 9));
println(string.count_occurrences("banane", "an"));
println(string.is_palindrome("kayak"));
