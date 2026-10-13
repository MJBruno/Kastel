// Exemple 464 : Réseau : construire une adresse de socket
//
// Sortie attendue :
// 10.1.2.3:443
// 443
// [::1]:8000

import std.net;

let ip = net.parse_ip("10.1.2.3").unwrap();
let a = socket_addr(ip, 443);
println(a.to_string());
println(a.port());
let b = socket_addr(ipv6_localhost().to_ip(), 8000);
println(b.to_string());
