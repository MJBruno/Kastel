// Serveur HTTP Kastel autonome : HTML, texte brut et JSON.
// Lancer depuis la racine du projet :
//   cargo run -q --bin kastel -- examples/serveur/04_serveur_multiformat.ks
// Ouvrir ensuite : http://127.0.0.1:8090
// Routes : / (HTML), /html, /text, /json
// Arret : Ctrl+C

import std.net;
from std.thread import sleep_ms;

const TABLE = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
const PORT = 8090;
const MAX_REQUEST = 8192;

// Les corps de cette demo sont ASCII : les accents HTML utilisent des entites.
// Cela garantit qu'un caractere correspond a un octet pour Content-Length.
func octets(chaine: str) -> List<int> {
    let resultat: List<int> = [];
    for c in chaine {
        if c == "\n" {
            resultat.add(10);
        } else if c == "\r" {
            resultat.add(13);
        } else if c == "\t" {
            resultat.add(9);
        } else {
            let index = TABLE.index_of(c);
            resultat.add(index < 0 ? 63 : 32 + index);
        }
    }
    return resultat;
}

func texte_ascii(donnees: List<int>) -> str {
    let resultat = "";
    for octet in donnees {
        if octet == 10 {
            resultat = resultat + "\n";
        } else if octet == 13 {
            resultat = resultat + "\r";
        } else if octet >= 32 && octet <= 126 {
            resultat = resultat + TABLE[octet - 32];
        } else {
            resultat = resultat + "?";
        }
    }
    return resultat;
}

func construire_reponse(code: int, raison: str, type_contenu: str, corps: str) -> str {
    return "HTTP/1.1 " + str(code) + " " + raison + "\r\n"
         + "Content-Type: " + type_contenu + "\r\n"
         + "Content-Length: " + str(corps.size()) + "\r\n"
         + "Connection: close\r\n"
         + "Cache-Control: no-store\r\n"
         + "X-Content-Type-Options: nosniff\r\n"
         + "\r\n"
         + corps;
}

func page_accueil() -> str {
    return "<!doctype html>\n"
         + "<html lang=\"fr\"><head><meta charset=\"utf-8\">\n"
         + "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n"
         + "<title>Kastel - serveur HTTP</title>\n"
         + "<style>body{font-family:Arial,sans-serif;max-width:720px;margin:3em auto;padding:0 1em;line-height:1.6;color:#222}h1{color:#7040a0}a{display:inline-block;margin:.35em 0}</style>\n"
         + "</head><body><h1>Bonjour depuis Kastel !</h1>\n"
         + "<p>Le serveur HTTP fonctionne. Choisissez un format :</p>\n"
         + "<ul><li><a href=\"/text\">Texte brut</a></li>\n"
         + "<li><a href=\"/json\">JSON</a></li>\n"
         + "<li><a href=\"/html\">Page HTML</a></li></ul>\n"
         + "<p>Serveur ecrit en Kastel, sur le port 8090.</p>\n"
         + "</body></html>\n";
}

func reponse_route(methode: str, chemin: str) -> str {
    if methode != "GET" {
        return construire_reponse(405, "Method Not Allowed", "text/plain; charset=utf-8",
            "Methode non autorisee. Utilisez GET.\n");
    }

    if chemin == "/" || chemin == "/html" {
        return construire_reponse(200, "OK", "text/html; charset=utf-8", page_accueil());
    }

    if chemin == "/text" {
        return construire_reponse(200, "OK", "text/plain; charset=utf-8",
            "Bonjour depuis Kastel !\n"
          + "Ceci est une reponse HTTP en texte brut.\n"
          + "Route : /text\n");
    }

    if chemin == "/json" {
        return construire_reponse(200, "OK", "application/json; charset=utf-8",
            "{\"langage\":\"Kastel\",\"ok\":true,\"port\":8090,\"message\":\"Le serveur fonctionne\"}");
    }

    return construire_reponse(404, "Not Found", "text/html; charset=utf-8",
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><title>404</title></head>"
      + "<body><h1>404 - Page introuvable</h1><p>Cette route n'existe pas.</p>"
      + "<p><a href=\"/\">Accueil</a></p></body></html>\n");
}

// Accepter un write partiel et retenter si un socket non bloquant n'est pas pret.
func envoyer_complet(client: TcpStream, donnees: List<int>) -> bool {
    let position = 0;
    let tours = 0;
    while position < donnees.size() && tours < 2000 {
        let reste = donnees.slice(position, donnees.size());
        let ecrits = client.write(reste);
        if ecrits > 0 {
            position += ecrits;
        } else {
            sleep_ms(2);
        }
        tours += 1;
    }
    return position == donnees.size();
}

class Connexion {
    let flux: TcpStream;
    let tampon: str = "";

    func initialize(client: TcpStream) {
        self.flux = client;
    }
}

// Une seule tentative de lecture par passage dans la boucle principale.
// Si read() retourne None, la connexion reste en attente sans bloquer le serveur.
func traiter(c: Connexion) -> bool {
    try {
        match c.flux.read(4096) {
            None => { return false; }
            Some(donnees) => {
                if donnees.is_empty() {
                    c.flux.close();
                    return true;
                }
                c.tampon = c.tampon + texte_ascii(donnees);
            }
        }

        if c.tampon.size() > MAX_REQUEST {
            let erreur = construire_reponse(431, "Request Header Fields Too Large",
                "text/plain; charset=utf-8", "Requete trop volumineuse.\n");
            envoyer_complet(c.flux, octets(erreur));
            c.flux.close();
            return true;
        }

        if !c.tampon.contains("\r\n\r\n") {
            return false;
        }

        let ligne = c.tampon.split("\r\n")[0];
        let morceaux = ligne.split(" ");
        if morceaux.size() < 3 {
            let erreur = construire_reponse(400, "Bad Request", "text/plain; charset=utf-8",
                "Requete HTTP invalide.\n");
            envoyer_complet(c.flux, octets(erreur));
            c.flux.close();
            return true;
        }

        let methode = morceaux[0];
        let chemin = morceaux[1].split("?")[0];
        let reponse = reponse_route(methode, chemin);
        let donnees = octets(reponse);

        println("{} {}", methode, chemin);
        if envoyer_complet(c.flux, donnees) {
            println(" -> reponse envoyee ({} octets)", str(donnees.size()));
        } else {
            println(" -> envoi incomplet");
        }
        c.flux.close();
        return true;
    } catch (e) {
        println("ERREUR CLIENT : {}", str(e));
        if !c.flux.is_closed() {
            c.flux.close();
        }
        return true;
    }
}

func servir(serveur: TcpListener) {
    let attente: List<Connexion> = [];
    while true {
        // Le listener est non bloquant : accepte uniquement les connexions disponibles.
        for client in serveur.accept_available(16) {
            attente.add(new Connexion(client));
        }

        let restantes: List<Connexion> = [];
        for c in attente {
            if !traiter(c) {
                restantes.add(c);
            }
        }
        attente = restantes;
        sleep_ms(5);
    }
}

let resultat = net.listen_tcp("127.0.0.1", PORT);
if resultat.is_err() {
    println("ERREUR : le port 8090 est indisponible. Fermez l'ancien serveur.");
} else {
    let serveur = resultat.unwrap();
    println("Serveur Kastel pret : http://127.0.0.1:8090");
    println("HTML  : http://127.0.0.1:8090/");
    println("TEXTE : http://127.0.0.1:8090/text");
    println("JSON  : http://127.0.0.1:8090/json");
    println("HTML  : http://127.0.0.1:8090/html");
    println("Arret : Ctrl+C");
    servir(serveur);
}
