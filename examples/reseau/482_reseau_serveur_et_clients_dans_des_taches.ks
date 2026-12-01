// Exemple 482 : Réseau : serveur et clients dans des tâches
//
// Sortie attendue :
// 15
// 15

import std.net;
from std.thread import spawn_task, join_task;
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

func serveur(l: TcpListener, attendus: int) -> int {
    let recus = 0;
    let flux: List<TcpStream> = [];
    while flux.size() < attendus {
        match l.accept() {
            Some(c) => { flux.add(c); }
            None => { yield_now(); }
        }
    }
    for s in flux {
        recus += lire_donnees(s).size();
    }
    return recus;
}

func client(port: int, message: str) -> int {
    let c = net.connect_tcp("127.0.0.1", port).unwrap();
    return c.write(octets(message));
}

let l = net.listen_tcp("127.0.0.1", 0).unwrap();
let port = l.local_socket_addr().port();
let s = spawn_task(serveur, l, 3);
let a = spawn_task(client, port, "salut");
let b = spawn_task(client, port, "hello");
let c = spawn_task(client, port, "hola!");
println(join_task(a) + join_task(b) + join_task(c));
println(join_task(s));
