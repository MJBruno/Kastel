// Exemple 358 : std.string : mise en forme
//
// Sortie attendue :
// Kastel
// Ok(000042)
// Ok(ab...)
// true
// Ok(bonjour to...)
// hello-kastel-world

import std.string;
println(string.capitalize("kastel"));
println(string.pad_left("42", 6, "0"));
println(string.pad_right("ab", 5, "."));
println(string.pad_left("trop long", 3, " ").is_ok());
println(string.truncate("bonjour tout le monde", 10, "..."));
println(string.slug("Hello Kastel World"));
