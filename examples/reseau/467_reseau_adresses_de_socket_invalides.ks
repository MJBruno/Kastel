// Exemple 467 : Réseau : adresses de socket invalides
//
// Sortie attendue :
// 127.0.0.1:80       true
// 127.0.0.1          false
// 127.0.0.1:99999    false
// localhost:80       false
// :80                false
// [::1]              false
// 10.0.0.1:0         true

import std.net;

let textes = ["127.0.0.1:80", "127.0.0.1", "127.0.0.1:99999", "localhost:80", ":80", "[::1]", "10.0.0.1:0"];
for t in textes {
    println("{:<18} {}", t, net.parse_socket_addr(t).is_ok());
}
