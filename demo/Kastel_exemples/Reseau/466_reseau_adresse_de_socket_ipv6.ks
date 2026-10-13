// Exemple 466 : Réseau : adresse de socket IPv6
//
// Sortie attendue :
// true
// 443
// [::1]:443
// true

import std.net;

let a = net.parse_socket_addr("[::1]:443").unwrap();
println(a.is_ipv6());
println(a.port());
println(a.to_string());
println(a.ip().is_loopback());
