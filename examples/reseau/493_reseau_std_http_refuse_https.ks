// Exemple 493 : Réseau : std.http refuse HTTPS
//
// Sortie attendue :
// true
// HTTPS non pris en charge

import std.net;
import std.http;

let r = http.get("https://example.com/");
println(r.is_err());
match r {
    Ok(rep) => println("inattendu"),
    Err(m) => println("HTTPS non pris en charge"),
}
