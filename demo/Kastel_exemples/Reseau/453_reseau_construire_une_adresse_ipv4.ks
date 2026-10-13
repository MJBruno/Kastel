// Exemple 453 : Réseau : construire une adresse IPv4
//
// Sortie attendue :
// 10.0.0.1
// [10, 0, 0, 1]
// 167772161
// 4294967040

import std.net;

let ip = ipv4(10, 0, 0, 1);
println(ip.to_string());
println(ip.octets());
println(ip.to_bits());
println(ipv4(255, 255, 255, 0).to_bits());
