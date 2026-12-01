// Exemple 146 : File avec une liste
//
// Sortie attendue :
// a
// ["b", "c", "d"]

let file = ["a", "b", "c"];
let premier = file.remove_at(0);
println(premier);
file.add("d");
println(file);
