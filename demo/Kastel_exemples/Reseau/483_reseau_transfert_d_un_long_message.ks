// Exemple 483 : Réseau : transfert d'un long message
//
// Sortie attendue :
// recu : 20000 octets
// somme de controle : 2493160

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
let donnees: List<int> = [];
for i in range(20000) {
    donnees.add(i % 251);
}
let envoye = 0;
let recu = 0;
let somme = 0;
while recu < donnees.size() {
    if envoye < donnees.size() {
        let fin = min(envoye + 4096, donnees.size());
        envoye += client.write(donnees.slice(envoye, fin));
    }
    match serveur.read(4096) {
        Some(d) => {
            recu += d.size();
            for b in d {
                somme += b;
            }
        }
        None => { yield_now(); }
    }
}
println("recu : {} octets", recu);
println("somme de controle : {}", somme);
