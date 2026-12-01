// Exemple 412 : Canal borné
//
// Sortie attendue :
// true
// true
// false
// true
// 2
// a
// false

let ch = channel<str>(2);
println(ch.try_send("a"));
println(ch.try_send("b"));
println(ch.try_send("c"));
println(ch.is_full());
println(ch.size());
println(ch.recv());
println(ch.is_full());
