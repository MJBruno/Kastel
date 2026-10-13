// Exemple 461 : Réseau : adresse de réseau et de diffusion
//
// Sortie attendue :
// 192.168.10.0
// 192.168.10.255
// 192.168.0.0
// 192.168.255.255

import std.net;

func reseau(ip: Ipv4Addr, prefixe: int) -> Ipv4Addr {
    let masque = (4294967295 << (32 - prefixe)) & 4294967295;
    return ipv4_from_bits(ip.to_bits() & masque);
}
func diffusion(ip: Ipv4Addr, prefixe: int) -> Ipv4Addr {
    let masque = (4294967295 << (32 - prefixe)) & 4294967295;
    let inverse = 4294967295 - masque;
    return ipv4_from_bits(ip.to_bits() | inverse);
}
let machine = ipv4(192, 168, 10, 77);
println(reseau(machine, 24).to_string());
println(diffusion(machine, 24).to_string());
println(reseau(machine, 16).to_string());
println(diffusion(machine, 16).to_string());
