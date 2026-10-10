// Exemple 421 : Sélection sur plusieurs canaux
//
// Sortie attendue :
// 0
// Some(bonjour)
// false

from std.thread import select_channels;
let a = channel<int>();
let b = channel<str>();
b.send("bonjour");
let r = select_channels([b]);
println(r.index);
println(r.value);
println(r.closed);
