// Exemple 469 : Réseau : résoudre une adresse littérale
//
// Sortie attendue :
// 1
// 127.0.0.1:80
// 80

import std.net;

let adresses = net.resolve_socket_addr("127.0.0.1:80").unwrap();
println(adresses.size());
println(adresses[0].to_string());
println(adresses[0].port());
