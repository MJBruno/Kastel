// Serveur web complet en Kastel : plusieurs pages, compteur de visites, page 404.
// Lancer : kastel 02_serveur_web.ks
// Puis ouvrir http://127.0.0.1:8080 dans un navigateur.
// Pour arreter : Ctrl+C, ou visiter http://127.0.0.1:8080/arret

import std.net;
from std.thread import sleep_ms;

const MENU = " <a href=\"/a-propos\">&Agrave; propos</a> <a href=\"/contact\">Contact</a>";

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

// ---------------------------------------------------------------------------
// Moteur du serveur : accepte les connexions, lit les requetes HTTP,
// appelle la fonction de routage, renvoie la reponse.
// ---------------------------------------------------------------------------

let actif = true;

class Connexion {
    let flux: TcpStream;
    let tampon: str = "";
    func initialize(f: TcpStream) {
        self.flux = f;
    }
}

func gabarit(titre: str, contenu: str) -> str {
    return "<!DOCTYPE html>\n<html lang=\"fr\">\n<head>\n<meta charset=\"utf-8\">\n"
         + "<title>" + titre + "</title>\n"
         + "<style>\n"
         + "body { font-family: Georgia, serif; max-width: 640px; margin: 3em auto; line-height: 1.6; color: #222; }\n"
         + "nav a { margin-right: 1em; }\n"
         + "h1 { color: #7a3e9d; }\n"
         + "footer { margin-top: 3em; font-size: 0.8em; color: #888; }\n"
         + "</style>\n</head>\n<body>\n"
         + "<nav><a href=\"/\">Accueil</a>" + MENU + "</nav>\n"
         + contenu
         + "\n<footer>Servi par un programme Kastel</footer>\n</body>\n</html>\n";
}

func motif(code: int) -> str {
    match code {
        200 => { return "OK"; }
        400 => { return "Bad Request"; }
        404 => { return "Not Found"; }
        405 => { return "Method Not Allowed"; }
        _ => { return "Erreur"; }
    }
}

func reponse(code: int, corps: str) -> str {
    return "HTTP/1.1 " + str(code) + " " + motif(code) + "\r\n"
         + "Content-Type: text/html; charset=utf-8\r\n"
         + "Content-Length: " + str(corps.size()) + "\r\n"
         + "Connection: close\r\n\r\n"
         + corps;
}

func envoyer(flux: TcpStream, donnees: List<int>) {
    let envoye = 0;
    while envoye < donnees.size() {
        envoye += flux.write(donnees.slice(envoye, donnees.size()));
        if envoye < donnees.size() {
            sleep_ms(1);
        }
    }
}

func fermer(flux: TcpStream) {
    if !flux.is_closed() {
        flux.close();
    }
}

// Retourne true quand la connexion est terminee (reponse envoyee ou abandon).
func traiter(c: Connexion, route: func(str, str) -> Tuple<int, str>) -> bool {
    try {
        match c.flux.read(4096) {
            None => { return false; }
            Some(d) => {
                if d.is_empty() {
                    fermer(c.flux);
                    return true;
                }
                c.tampon = c.tampon + texte(d);
            }
        }
        if !c.tampon.contains("\r\n\r\n") {
            return false;
        }
        let ligne = c.tampon.split("\r\n")[0].split(" ");
        if ligne.size() < 3 {
            envoyer(c.flux, octets(reponse(400, gabarit("Erreur 400", "<h1>400</h1><p>Requete invalide.</p>"))));
            fermer(c.flux);
            return true;
        }
        let methode = ligne[0];
        let chemin = ligne[1].split("?")[0];
        let r = route(methode, chemin);
        println("{} {} -> {}", methode, chemin, r[0]);
        envoyer(c.flux, octets(reponse(r[0], r[1])));
        fermer(c.flux);
        return true;
    } catch (e) {
        fermer(c.flux);
        return true;
    }
}

func servir(ecoute: TcpListener, route: func(str, str) -> Tuple<int, str>) {
    let attente: List<Connexion> = [];
    while actif {
        for s in ecoute.accept_available(16) {
            attente.add(new Connexion(s));
        }
        let restantes: List<Connexion> = [];
        for c in attente {
            if !traiter(c, route) {
                restantes.add(c);
            }
        }
        attente = restantes;
        sleep_ms(5);
    }
    println("Serveur arrete.");
}

func demarrer(port: int, route: func(str, str) -> Tuple<int, str>) {
    let ecoute = net.listen_tcp("127.0.0.1", port);
    if ecoute.is_err() {
        println("Impossible d'ouvrir le port {} (deja utilise ?)", port);
        return;
    }
    println("Serveur pret : http://127.0.0.1:{}  (Ctrl+C ou /arret pour arreter)", port);
    servir(ecoute.unwrap(), route);
}

// ---------------------------------------------------------------------------
// Le contenu du site : tout le texte est ecrit ici, dans le programme.
// ---------------------------------------------------------------------------

let visites = 0;

func route(methode: str, chemin: str) -> Tuple<int, str> {
    if methode != "GET" {
        return (405, gabarit("Erreur 405", "<h1>405</h1><p>Seule la methode GET est acceptee.</p>"));
    }
    if chemin == "/" {
        visites += 1;
        return (200, gabarit("Accueil",
            "<h1>Bienvenue sur mon serveur Kastel</h1>\n"
            + "<p>Cette page n'existe dans aucun fichier : son texte est &eacute;crit dans le programme "
            + "et envoy&eacute; au navigateur par un vrai serveur HTTP.</p>\n"
            + "<ul>\n<li><a href=\"/a-propos\">&Agrave; propos</a></li>\n"
            + "<li><a href=\"/contact\">Contact</a></li>\n"
            + "<li><a href=\"/arret\">Arr&ecirc;ter le serveur</a></li>\n</ul>\n"
            + "<p>Vous &ecirc;tes le visiteur n&deg; <strong>" + str(visites) + "</strong>.</p>"));
    }
    if chemin == "/a-propos" {
        return (200, gabarit("A propos",
            "<h1>&Agrave; propos</h1>\n"
            + "<p>Ce site est servi par un programme &eacute;crit en Kastel, avec <code>std.net</code>.</p>\n"
            + "<p>Le programme &eacute;coute sur le port 8080, lit la requ&ecirc;te du navigateur, "
            + "choisit une page selon l'adresse demand&eacute;e et renvoie du HTML.</p>"));
    }
    if chemin == "/contact" {
        return (200, gabarit("Contact",
            "<h1>Contact</h1>\n<p>&Eacute;crivez-nous : <strong>bonjour@exemple.org</strong></p>"));
    }
    if chemin == "/arret" {
        actif = false;
        return (200, gabarit("Arret", "<h1>Au revoir</h1><p>Le serveur s'arr&ecirc;te.</p>"));
    }
    return (404, gabarit("Introuvable",
        "<h1>404</h1><p>La page <code>" + chemin + "</code> n'existe pas.</p>"));
}

demarrer(8080, route);
