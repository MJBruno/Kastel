// Exemple 463 : Réseau : analyser une adresse de socket
//
// Sortie attendue :
// 127.0.0.1
// 8080
// 127.0.0.1:8080
// true
// false

import std.net;

let a = net.parse_socket_addr("127.0.0.1:8080").unwrap();
println(a.ip().to_string());
println(a.port());
println(a.to_string());
println(a.is_ipv4());
println(a.is_ipv6());
