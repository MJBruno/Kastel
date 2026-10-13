// Exemple 462 : Réseau : hôtes d'un sous-réseau
//
// Sortie attendue :
// 254
// 62
// 10.20.30.65
// 10.20.30.126

import std.net;

func hotes(prefixe: int) -> int {
    return pow(2, 32 - prefixe) - 2;
}
func premier_hote(ip: Ipv4Addr, prefixe: int) -> Ipv4Addr {
    let masque = (4294967295 << (32 - prefixe)) & 4294967295;
    return ipv4_from_bits((ip.to_bits() & masque) + 1);
}
func dernier_hote(ip: Ipv4Addr, prefixe: int) -> Ipv4Addr {
    let masque = (4294967295 << (32 - prefixe)) & 4294967295;
    let diff = (ip.to_bits() & masque) + (4294967295 - masque);
    return ipv4_from_bits(diff - 1);
}
let ip = ipv4(10, 20, 30, 70);
println(hotes(24));
println(hotes(26));
println(premier_hote(ip, 26).to_string());
println(dernier_hote(ip, 26).to_string());
