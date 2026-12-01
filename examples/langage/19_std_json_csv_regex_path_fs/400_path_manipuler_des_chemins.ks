// Exemple 400 : Path : manipuler des chemins
//
// Sortie attendue :
// rapport.txt
// Some(txt)
// Some(rapport)
// None
// false
// true
// 5

import std.path;
let p = "donnees/2026/rapport.txt";
println(path.basename(p));
println(path.extension(p));
println(path.stem(p));
println(path.extension("Makefile"));
println(path.is_absolute(p));
println(path.is_absolute("/etc/hosts"));
println(path.join(["a", "b", "c"]).size());
