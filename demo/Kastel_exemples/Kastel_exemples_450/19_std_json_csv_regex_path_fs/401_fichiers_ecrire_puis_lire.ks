// Exemple 401 : Fichiers : écrire puis lire
//
// Sortie attendue :
// true
// bonjour
// monde
//
// ["bonjour", "monde"]
// 14
// false

import std.fs;
let nom = "kastel_exemple_a.txt";
fs.write_text(nom, "bonjour\nmonde\n").unwrap();
println(fs.exists(nom));
println(fs.read_text(nom).unwrap());
println(fs.read_lines(nom).unwrap());
println(fs.size_of(nom).unwrap());
fs.delete_file(nom).unwrap();
println(fs.exists(nom));
