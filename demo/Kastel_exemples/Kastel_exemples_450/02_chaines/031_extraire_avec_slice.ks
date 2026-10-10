// Exemple 031 : Extraire avec slice
//
// Sortie attendue :
// bcd
// cdefgh
// fgh

let s = "abcdefgh";
println(s.slice(1, 4));
println(s.slice(2, 8));
println(s.slice(-3, 8));
