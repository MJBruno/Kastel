// Serveur web minimal en Kastel.
// Lancer : kastel 01_serveur_minimal.ks
// Puis ouvrir http://127.0.0.1:8080 dans un navigateur (Ctrl+C pour arreter).

import std.net;
from std.thread import sleep_ms;

const TABLE = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";

// Kastel n'a pas de conversion native texte <-> octets : on passe par une table ASCII.
// Les caracteres non ASCII deviennent "?" : pour les accents, utiliser des entites HTML (&eacute; ...).
func octets(chaine: str) -> List<int> {
    let r: List<int> = [];
    for c in chaine {
        if c == "\n" {
            r.add(10);
        } else if c == "\r" {
            r.add(13);
        } else if c == "\t" {
            r.add(9);
        } else {
            let i = TABLE.index_of(c);
            r.add(i < 0 ? 63 : 32 + i);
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
        } else if b >= 32 && b <= 126 {
            r = r + TABLE[b - 32];
        } else {
            r = r + "?";
        }
    }
    return r;
}

let page = "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Kastel</title></head>"
         + "<body><h1>Bonjour depuis Kastel !</h1>"
         + "<p>Ce texte est &eacute;crit directement dans le programme.</p></body></html>";

let reponse = "HTTP/1.1 200 OK\r\n"
            + "Content-Type: text/html; charset=utf-8\r\n"
            + "Content-Length: " + str(page.size()) + "\r\n"
            + "Connection: close\r\n\r\n"
            + page;

let ecoute = net.listen_tcp("127.0.0.1", 8080);
if ecoute.is_err() {
    println("Impossible d'ouvrir le port 8080 (deja utilise ?)");
} else {
    let serveur = ecoute.unwrap();
    println("Serveur pret : http://127.0.0.1:8080  (Ctrl+C pour arreter)");
    while true {
        match serveur.accept() {
            Some(client) => {
                try {
                    // on attend le debut de la requete du navigateur, puis on repond
                    let recu = false;
                    while !recu {
                        match client.read(4096) {
                            Some(d) => { recu = true; }
                            None => { sleep_ms(2); }
                        }
                    }
                    client.write(octets(reponse));
                    println("page envoyee");
                } catch (e) {
                    println("client deconnecte");
                }
                if !client.is_closed() {
                    client.close();
                }
            }
            None => { sleep_ms(10); }
        }
    }
}
