// Exemple 460 : Réseau : adresses invalides
//
// Sortie attendue :
// 192.168.1.1  valide
// 256.1.1.1    invalide
// 1.2.3        invalide
// abc          invalide
// 1.2.3.4.5    invalide
// ::1          valide
// ::g          invalide
//              invalide
// 2 valides sur 8

import std.net;

let textes = ["192.168.1.1", "256.1.1.1", "1.2.3", "abc", "1.2.3.4.5", "::1", "::g", ""];
let valides = 0;
for t in textes {
    match net.parse_ip(t) {
        Ok(ip) => {
            valides += 1;
            println("{:<12} valide", t);
        }
        Err(m) => println("{:<12} invalide", t),
    }
}
println("{} valides sur {}", valides, textes.size());
