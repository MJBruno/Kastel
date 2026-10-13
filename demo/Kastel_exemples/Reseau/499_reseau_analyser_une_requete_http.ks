// Exemple 499 : Réseau : analyser une requête HTTP
//
// Sortie attendue :
// POST
// /api/items
// exemple.org
// 13
// 6
// true
// true

import std.net;

func analyser(requete: str) -> Result<Dict<str, str>, str> {
    let lignes = requete.split("\r\n");
    let debut = lignes[0].split(" ");
    if debut.size() != 3 {
        return Err("ligne de requete invalide");
    }
    let r = {};
    r["methode"] = debut[0];
    r["chemin"] = debut[1];
    r["version"] = debut[2];
    for i in range(1, lignes.size()) {
        let l = lignes[i];
        if l.is_empty() {
            break;
        }
        let pos = l.index_of(":");
        if pos < 0 {
            return Err("en-tete invalide : " + l);
        }
        r[l.substring(0, pos).lower()] = l.substring(pos + 1, l.size() - pos - 1).trim();
    }
    return Ok(r);
}
let ok = analyser("POST /api/items HTTP/1.1\r\nHost: exemple.org\r\nContent-Length: 12\r\nX-Id: 7\r\n\r\n");
let d = ok.unwrap();
println(d["methode"]);
println(d["chemin"]);
println(d["host"]);
println(d["content-length"].to_int() + 1);
println(d.size());
println(analyser("MAUVAISE REQUETE").is_err());
println(analyser("GET / HTTP/1.1\r\nsans deux points\r\n\r\n").is_err());
