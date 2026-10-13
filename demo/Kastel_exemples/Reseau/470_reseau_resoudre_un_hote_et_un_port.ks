// Exemple 470 : Réseau : résoudre un hôte et un port
//
// Sortie attendue :
// 1
// 127.0.0.1 sur le port 9000
// false

import std.net;

let adresses = net.resolve_host("127.0.0.1", 9000).unwrap();
println(adresses.size());
for a in adresses {
    println("{} sur le port {}", a.ip().to_string(), a.port());
}
println(net.resolve_host("127.0.0.1", 70000).is_err());
