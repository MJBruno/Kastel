// Exemple 496 : Réseau : en-têtes HTTP invalides
//
// Sortie attendue :
// true
// true

import std.net;
import std.http;

let mauvais_nom = { "Mon En-tete": "x" };
let mauvaise_valeur = { "X-Test": "a\r\nInjection: oui" };
println(http.request("GET", "http://127.0.0.1:9/", mauvais_nom, None).is_err());
println(http.request("GET", "http://127.0.0.1:9/", mauvaise_valeur, None).is_err());
