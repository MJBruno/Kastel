// Exemple 494 : Réseau : URL HTTP invalides
//
// Sortie attendue :
// 6 URL refusees sur 6

import std.net;
import std.http;

let urls = ["ftp://exemple.org/", "http://", "http://utilisateur@hote/", "http://hote:abc/", "http://ho te/", "http://hote/#ancre"];
let refusees = 0;
for u in urls {
    if http.get(u).is_err() {
        refusees += 1;
    }
}
println("{} URL refusees sur {}", refusees, urls.size());
