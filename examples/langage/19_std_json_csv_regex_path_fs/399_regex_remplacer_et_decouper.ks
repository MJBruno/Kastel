// Exemple 399 : Regex : remplacer et découper
//
// Sortie attendue :
// a#b##c###
// ["a", "b", "c", "d"]
// 1\+1=2\?

import std.regex;
println(regex.replace("[0-9]", "a1b22c333", "#").unwrap());
println(regex.split("[,;]", "a,b;c,d").unwrap());
println(regex.escape("1+1=2?"));
