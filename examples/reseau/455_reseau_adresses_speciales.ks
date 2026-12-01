// Exemple 455 : Réseau : adresses spéciales
//
// Sortie attendue :
// 127.0.0.1
// 0.0.0.0
// 255.255.255.255
// true
// true
// true
// ::1
// ::

import std.net;

let local = ipv4_localhost();
let vide = ipv4_unspecified();
let diffusion = ipv4_broadcast();
println(local.to_string());
println(vide.to_string());
println(diffusion.to_string());
println(local.is_loopback());
println(vide.is_unspecified());
println(diffusion.is_broadcast());
println(ipv6_localhost().to_string());
println(ipv6_unspecified().to_string());
