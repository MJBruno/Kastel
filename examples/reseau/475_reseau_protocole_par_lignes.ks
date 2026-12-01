// Exemple 475 : Réseau : protocole par lignes
//
// Sortie attendue :
// PING -> PONG
// HEURE -> 12:00
// QUIT -> AU REVOIR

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

func attendre_client(l: TcpListener) -> TcpStream {
    while true {
        match l.accept() {
            Some(c) => { return c; }
            None => { yield_now(); }
        }
    }
}

func lire_donnees(s: TcpStream) -> List<int> {
    while true {
        match s.read(4096) {
            Some(d) => { return d; }
            None => { yield_now(); }
        }
    }
}

func tout_lire(s: TcpStream) -> List<int> {
    let r: List<int> = [];
    while true {
        match s.read(4096) {
            Some(d) => {
                if d.is_empty() {
                    return r;
                }
                for b in d {
                    r.add(b);
                }
            }
            None => { yield_now(); }
        }
    }
    return r;
}

let l = net.listen_tcp("127.0.0.1", 0).unwrap();
let client = net.connect_tcp("127.0.0.1", l.local_socket_addr().port()).unwrap();
let serveur = attendre_client(l);
for commande in ["PING", "HEURE", "QUIT"] {
    client.write(octets(commande + "\n"));
    let ligne = texte(lire_donnees(serveur)).trim();
    let reponse = "ERREUR";
    if ligne == "PING" {
        reponse = "PONG";
    } else if ligne == "HEURE" {
        reponse = "12:00";
    } else if ligne == "QUIT" {
        reponse = "AU REVOIR";
    }
    serveur.write(octets(reponse + "\n"));
    println("{} -> {}", commande, texte(lire_donnees(client)).trim());
}
