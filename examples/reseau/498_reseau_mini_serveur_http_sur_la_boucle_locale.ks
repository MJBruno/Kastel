// Exemple 498 : Réseau : mini serveur HTTP sur la boucle locale
//
// Sortie attendue :
// requete : GET /index.html HTTP/1.1
// statut : HTTP/1.1 200 OK
// code : 200
// corps : Bonjour depuis Kastel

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

client.write(octets("GET /index.html HTTP/1.1\r\nHost: localhost\r\n\r\n"));
let requete = texte(lire_donnees(serveur));
let premiere_ligne = requete.split("\r\n")[0];
println("requete : {}", premiere_ligne);

let corps = "Bonjour depuis Kastel";
let reponse = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: " + str(corps.size()) + "\r\nConnection: close\r\n\r\n" + corps;
serveur.write(octets(reponse));
serveur.close();

let recu = texte(tout_lire(client));
let ligne_statut = recu.split("\r\n")[0];
println("statut : {}", ligne_statut);
println("code : {}", ligne_statut.split(" ")[1].to_int());
let morceaux = recu.split("\r\n\r\n");
println("corps : {}", morceaux[1]);
