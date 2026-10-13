// Exemple 458 : Réseau : de IPv4 vers IpAddr
//
// Sortie attendue :
// 203.0.113.9
// true
// IPv4 : 203.0.113.9
// true

import std.net;

let v4 = ipv4(203, 0, 113, 9);
let ip = v4.to_ip();
println(ip.to_string());
println(ip.is_v4());
match ip.as_ipv4() {
    Some(a) => println("IPv4 : {}", a.to_string()),
    None => println("pas IPv4"),
}
println(ip.as_ipv6().is_none());
