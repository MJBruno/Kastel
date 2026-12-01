// Exemple 451 : Réseau : analyser une adresse IPv4
//
// Sortie attendue :
// 192.168.1.42
// true
// false
// false

import std.net;

match net.parse_ip("192.168.1.42") {
    Ok(ip) => {
        println(ip.to_string());
        println(ip.is_v4());
        println(ip.is_v6());
        println(ip.is_loopback());
    }
    Err(m) => println("adresse invalide"),
}
