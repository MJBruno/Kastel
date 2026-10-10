// Exemple 391 : JSON : aller-retour
//
// Sortie attendue :
// {"id":7,"tags":["a","b"],"ok":true}
// 8
// 2
// true

import std.json;
let original = { "id": 7, "tags": ["a", "b"], "ok": true };
let texte = json.encode(original).unwrap();
println(texte);
let copie = json.decode(texte).unwrap();
println(copie["id"] + 1);
println(copie["tags"].size());
println(json.encode(copie).unwrap() == texte);
