// Exemple 485 : Réseau : envoyer un datagramme UDP
//
// Sortie attendue :
// recu : salut udp
// de : 127.0.0.1
// port de l'expediteur correct : true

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
let port_a = a.local_socket_addr().port();
let port_b = b.local_socket_addr().port();
a.send_to(octets("salut udp"), "127.0.0.1", port_b);
match attendre_datagramme(b) {
    (donnees, hote, port) => {
        println("recu : {}", texte(donnees));
        println("de : {}", hote);
        println("port de l'expediteur correct : {}", port == port_a);
    }
}
