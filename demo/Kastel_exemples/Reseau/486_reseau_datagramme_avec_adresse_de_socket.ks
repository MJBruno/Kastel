// Exemple 486 : Réseau : datagramme avec adresse de socket
//
// Sortie attendue :
// octets envoyes : 14
// via SocketAddr
// 127.0.0.1
// true

import std.net;
from std.thread import yield_now;

const TABLE = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";

// Kastel n'a pas de conversion native texte <-> octets : on utilise une table ASCII.
func octets(chaine: str) -> List<int> {
    let r: List<int> = [];
    for c in chaine {
        if c == "\n" {
            r.add(10);
        } else if c == "\r" {
            r.add(13);
        } else {
            r.add(32 + TABLE.index_of(c));
        }
    }
    return r;
}

func texte(donnees: List<int>) -> str {
    let r = "";
    for b in donnees {
        if b == 10 {
            r = r + "\n";
        } else if b == 13 {
            r = r + "\r";
        } else {
            r = r + TABLE[b - 32];
        }
    }
    return r;
}

func attendre_datagramme(s: UdpSocket) -> Tuple<List<int>, str, int> {
    while true {
        match s.recv_from(1024) {
            Some(r) => { return r; }
            None => { yield_now(); }
        }
    }
}

let a = net.bind_udp("127.0.0.1", 0).unwrap();
let b = net.bind_udp("127.0.0.1", 0).unwrap();
let cible = b.local_socket_addr();
let n = a.send_to_addr(octets("via SocketAddr"), cible);
println("octets envoyes : {}", n);
let r: Option<Tuple<List<int>, SocketAddr>> = None;
while r.is_none() {
    r = b.recv_from_addr(1024);
    if r.is_none() {
        yield_now();
    }
}
let paire = r.unwrap();
println(texte(paire[0]));
println(paire[1].ip().to_string());
println(paire[1].port() == a.local_socket_addr().port());
