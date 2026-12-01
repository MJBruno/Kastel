// Exemple 500 : Réseau : routeur HTTP sur la boucle locale
//
// Sortie attendue :
// GET    /              -> 200 accueil
// GET    /bonjour/Ana   -> 200 Bonjour Ana !
// GET    /absent        -> 404 introuvable
// DELETE /              -> 405 methode refusee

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

func router(methode: str, chemin: str) -> Tuple<int, str> {
    if methode != "GET" {
        return (405, "methode refusee");
    }
    if chemin == "/" {
        return (200, "accueil");
    }
    if chemin.starts_with("/bonjour/") {
        return (200, "Bonjour " + chemin.substring(9, chemin.size() - 9) + " !");
    }
    return (404, "introuvable");
}

func repondre(l: TcpListener) {
    let s = attendre_client(l);
    let ligne = texte(lire_donnees(s)).split("\r\n")[0].split(" ");
    let r = router(ligne[0], ligne[1]);
    let motif = r[0] == 200 ? "OK" : "Erreur";
    s.write(octets("HTTP/1.1 " + str(r[0]) + " " + motif + "\r\nConnection: close\r\n\r\n" + r[1]));
    s.close();
}

let l = net.listen_tcp("127.0.0.1", 0).unwrap();
let port = l.local_socket_addr().port();
let requetes = [("GET", "/"), ("GET", "/bonjour/Ana"), ("GET", "/absent"), ("DELETE", "/")];
for q in requetes {
    let c = net.connect_tcp("127.0.0.1", port).unwrap();
    c.write(octets(q[0] + " " + q[1] + " HTTP/1.1\r\nHost: x\r\n\r\n"));
    repondre(l);
    let recu = texte(tout_lire(c));
    let statut = recu.split("\r\n")[0].split(" ")[1];
    let corps = recu.split("\r\n\r\n")[1];
    println("{:<6} {:<14} -> {} {}", q[0], q[1], statut, corps);
}
