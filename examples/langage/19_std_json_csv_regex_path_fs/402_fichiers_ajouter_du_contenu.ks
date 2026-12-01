// Exemple 402 : Fichiers : ajouter du contenu
//
// Sortie attendue :
// 3
// ligne 3

import std.fs;
let nom = "kastel_exemple_b.txt";
fs.write_text(nom, "ligne 1\n").unwrap();
fs.append_text(nom, "ligne 2\n").unwrap();
fs.append_text(nom, "ligne 3\n").unwrap();
let lignes = fs.read_lines(nom).unwrap();
println(lignes.size());
println(lignes.last());
fs.delete_file(nom).unwrap();
