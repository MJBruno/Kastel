// Exemple 414 : Fermer un canal
//
// Sortie attendue :
// false
// true
// 1
// envoi impossible sur un canal ferme

let ch = channel<int>();
println(ch.is_closed());
ch.send(1);
ch.close();
println(ch.is_closed());
println(ch.recv());
try {
    ch.send(2);
} catch (e) {
    println("envoi impossible sur un canal ferme");
}
