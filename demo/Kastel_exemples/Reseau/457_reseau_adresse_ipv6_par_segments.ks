// Exemple 457 : Réseau : adresse IPv6 par segments
//
// Sortie attendue :
// 2001:db8::1
// [8193, 3512, 0, 0, 0, 0, 0, 1]
// false
// true
// true

import std.net;

let a = ipv6(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);
println(a.to_string());
println(a.segments());
println(a.is_loopback());
let b = ipv6(0xfe80, 0, 0, 0, 0, 0, 0, 1);
println(b.is_unicast_link_local());
let c = ipv6(0xfd00, 0, 0, 0, 0, 0, 0, 1);
println(c.is_unique_local());
