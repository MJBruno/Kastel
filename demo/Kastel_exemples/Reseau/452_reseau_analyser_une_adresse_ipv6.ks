// Exemple 452 : Réseau : analyser une adresse IPv6
//
// Sortie attendue :
// true
// true
// 2001:db8::ff00:42
// false
// true

import std.net;

let a = net.parse_ip("::1").unwrap();
println(a.is_v6());
println(a.is_loopback());
let b = net.parse_ip("2001:db8:0:0:0:0:ff00:42").unwrap();
println(b.to_string());
println(b.is_multicast());
let c = net.parse_ip("ff02::1").unwrap();
println(c.is_multicast());
