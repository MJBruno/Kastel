// Exemple 034 : Nettoyer les espaces
//
// Sortie attendue :
// [salut]
// [salut   ]
// [   salut]

let s = "   salut   ";
println("[" + s.trim() + "]");
println("[" + s.trim_start() + "]");
println("[" + s.trim_end() + "]");
