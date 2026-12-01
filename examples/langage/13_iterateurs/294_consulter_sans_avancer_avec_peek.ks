// Exemple 294 : Consulter sans avancer avec peek
//
// Sortie attendue :
// a
// a
// a
// b

let it = ["a", "b", "c"].iter();
println(it.peek());
println(it.peek());
println(it.next());
println(it.peek());
