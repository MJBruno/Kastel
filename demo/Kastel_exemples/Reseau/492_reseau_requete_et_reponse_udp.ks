// Exemple 492 : Réseau : requête et réponse UDP
//
// Sortie attendue :
// resultat : 42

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

let serveur = net.bind_udp("127.0.0.1", 0).unwrap();
let client = net.bind_udp("127.0.0.1", 0).unwrap();
let port_s = serveur.local_socket_addr().port();
client.send_to(octets("MUL 6 7"), "127.0.0.1", port_s);
let requete = attendre_datagramme(serveur);
let morceaux = texte(requete[0]).split(" ");
let reponse = "ERREUR";
if morceaux[0] == "MUL" {
    reponse = str(morceaux[1].to_int() * morceaux[2].to_int());
}
serveur.send_to(octets(reponse), requete[1], requete[2]);
println("resultat : {}", texte(attendre_datagramme(client)[0]));
