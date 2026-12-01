// Exemple 459 : Réseau : IPv4 encapsulée dans IPv6
//
// Sortie attendue :
// ::ffff:192.168.0.1
// true
// retour : 192.168.0.1

import std.net;

let v4 = ipv4(192, 168, 0, 1);
let v6 = v4.to_ipv6_mapped();
println(v6.to_string());
println(v6.is_ipv4_mapped());
match v6.to_ipv4() {
    Some(a) => println("retour : {}", a.to_string()),
    None => println("pas convertible"),
}
