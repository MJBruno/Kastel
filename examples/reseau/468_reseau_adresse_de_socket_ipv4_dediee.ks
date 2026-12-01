// Exemple 468 : Réseau : adresse de socket IPv4 dédiée
//
// Sortie attendue :
// 10.0.0.5
// 9000
// 10.0.0.5:9000
// 10.0.0.5:9000
// true
// true

import std.net;

let a = socket_addr_v4(ipv4(10, 0, 0, 5), 9000);
println(a.ip().to_string());
println(a.port());
println(a.to_string());
println(a.to_socket_addr().to_string());
let g = a.to_socket_addr();
println(g.as_v4().is_some());
println(g.as_v6().is_none());
