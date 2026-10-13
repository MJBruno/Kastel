// Exemple 495 : Réseau : méthode HTTP invalide
//
// Sortie attendue :
// true
// true

import std.net;
import std.http;

let entetes = { "Accept": "text/plain" };
println(http.request("GE T", "http://127.0.0.1:9/", entetes, None).is_err());
println(http.request("", "http://127.0.0.1:9/", entetes, None).is_err());
