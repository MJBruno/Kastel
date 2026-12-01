# Serveur web en Kastel : afficher du texte écrit dans le programme

Quatre programmes, du plus simple au plus complet. Le texte des pages est écrit dans le code, pas dans des fichiers.

1. `01_serveur_minimal.ks` : une seule page, environ 40 lignes utiles.
2. `02_serveur_web.ks` : plusieurs pages (`/`, `/a-propos`, `/contact`), compteur de visites, page 404, arrêt par `/arret`.
3. `03_serveur_blog.ks` : un petit blog dont les articles sont écrits dans le programme (`/article/1`, `/article/2`…).
4. `04_serveur_multiformat.ks` : un même serveur qui répond en HTML, texte brut et JSON (`/`, `/html`, `/text`, `/json`), sur le port 8090.

## Lancer

    kastel 02_serveur_web.ks

Puis ouvrir dans le navigateur : http://127.0.0.1:8080

Pour arrêter : Ctrl+C dans le terminal, ou visiter http://127.0.0.1:8080/arret (programmes 2 et 3).

## Comment ça marche

- `net.listen_tcp("127.0.0.1", 8080)` ouvre le port.
- Les sockets de `std.net` sont non bloquantes : `accept()` et `read()` renvoient `None` quand il n'y a rien, d'où la boucle avec `sleep_ms(...)`.
- Le navigateur envoie une requête texte (`GET /a-propos HTTP/1.1` + en-têtes). Le programme lit la première ligne, choisit la page selon le chemin, puis renvoie `HTTP/1.1 200 OK`, des en-têtes, une ligne vide et le HTML.
- Kastel n'a pas de conversion native texte/octets : `octets()` et `texte()` utilisent une table ASCII. Les accents sont donc écrits en entités HTML (`&eacute;`, `&agrave;`…).
- `Content-Length` est calculé avec la taille du texte, ce qui est exact car tout est en ASCII.

## À savoir

- Le serveur écoute seulement sur `127.0.0.1` (votre machine). Pour l'ouvrir au réseau local, remplacer par `"0.0.0.0"` (le pare-feu peut demander une autorisation).
- Si le port 8080 est occupé, le programme l'indique ; changer le numéro de port à la dernière ligne (`demarrer(8080, route)`).
- Les programmes ont été testés avec de vraies requêtes HTTP sur l'interpréteur de contrôle en Python, pas sur le vrai compilateur Kastel. Si quelque chose échoue chez vous, envoyez-moi le message d'erreur.
