// Exemple 456 : Réseau : classer des adresses IPv4
//
// Sortie attendue :
// 10.1.2.3       privee
// 172.16.0.1     privee
// 172.32.0.1     publique
// 192.168.0.1    privee
// 127.0.0.1      boucle locale
// 169.254.1.1    lien local
// 224.0.0.1      multicast
// 192.0.2.1      documentation
// 8.8.8.8        publique

import std.net;

let adresses = [ipv4(10, 1, 2, 3), ipv4(172, 16, 0, 1), ipv4(172, 32, 0, 1), ipv4(192, 168, 0, 1),
                ipv4(127, 0, 0, 1), ipv4(169, 254, 1, 1), ipv4(224, 0, 0, 1), ipv4(192, 0, 2, 1), ipv4(8, 8, 8, 8)];
for a in adresses {
    let famille = "publique";
    if a.is_private() {
        famille = "privee";
    } else if a.is_loopback() {
        famille = "boucle locale";
    } else if a.is_link_local() {
        famille = "lien local";
    } else if a.is_multicast() {
        famille = "multicast";
    } else if a.is_documentation() {
        famille = "documentation";
    }
    println("{:<14} {}", a.to_string(), famille);
}
