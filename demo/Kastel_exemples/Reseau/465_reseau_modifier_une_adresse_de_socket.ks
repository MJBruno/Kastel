// Exemple 465 : Réseau : modifier une adresse de socket
//
// Sortie attendue :
// 192.168.0.10:8080
// 10.0.0.1:8080

import std.net;

let a = net.parse_socket_addr("192.168.0.10:80").unwrap();
a.set_port(8080);
println(a.to_string());
a.set_ip(net.parse_ip("10.0.0.1").unwrap());
println(a.to_string());
