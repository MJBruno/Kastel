// Exemple 454 : Réseau : adresse IPv4 depuis un entier
//
// Sortie attendue :
// 192.168.1.1
// [192, 168, 1, 1]
// 1.2.3.4
// 16909060

import std.net;

let ip = ipv4_from_bits(3232235777);
println(ip.to_string());
println(ip.octets());
println(ipv4_from_bits(16909060).to_string());
println(ipv4(1, 2, 3, 4).to_bits());
