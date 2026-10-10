// Exemple 378 : std.version : constantes
//
// Sortie attendue :
// 1.0.0
// 1
// stable

import std.version { VERSION, API_VERSION, STATUS };
println(VERSION);
println(API_VERSION);
println(STATUS);
