// Exemple 029 : Recherche dans une chaîne
//
// Sortie attendue :
// true
// true
// true
// 0
// 11
// -1

let s = "un chat et un chien";
println(s.contains("chat"));
println(s.starts_with("un"));
println(s.ends_with("chien"));
println(s.index_of("un"));
println(s.last_index_of("un"));
println(s.index_of("zebre"));
