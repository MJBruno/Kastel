// Exemple 422 : Sélection avec délai
//
// Sortie attendue :
// -1
// None
// 0
// Some(5)

from std.thread import select_channels;
let c = channel<int>();
let r = select_channels([c], 20);
println(r.index);
println(r.value);
c.send(5);
let r2 = select_channels([c], 20);
println(r2.index);
println(r2.value);
