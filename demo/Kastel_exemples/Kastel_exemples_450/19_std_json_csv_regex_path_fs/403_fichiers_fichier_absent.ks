// Exemple 403 : Fichiers : fichier absent
//
// Sortie attendue :
// true
// defaut
// false

import std.fs;
println(fs.read_text("kastel_inexistant_zzz.txt").is_err());
println(fs.read_text_or("kastel_inexistant_zzz.txt", "defaut"));
println(fs.exists("kastel_inexistant_zzz.txt"));
