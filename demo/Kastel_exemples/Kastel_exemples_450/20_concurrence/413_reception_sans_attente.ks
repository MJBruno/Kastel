// Exemple 413 : Réception sans attente
//
// Sortie attendue :
// None
// Some(42)
// None
// true

let ch = channel<int>();
println(ch.try_recv());
ch.send(42);
println(ch.try_recv());
println(ch.try_recv());
println(ch.is_empty());
