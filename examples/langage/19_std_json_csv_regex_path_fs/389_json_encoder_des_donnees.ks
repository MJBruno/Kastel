// Exemple 389 : JSON : encoder des données
//
// Sortie attendue :
// Ok({"nom":"Ana","age":31,"actif":true})
// Ok([1,2,3])
// Ok({"nom":"Bob","tags":["a","b"]})
// Ok("texte")
// Ok(null)

import std.json;
println(json.encode({ "nom": "Ana", "age": 31, "actif": true }));
println(json.encode([1, 2, 3]));
println(json.encode({ nom: "Bob", tags: ["a", "b"] }));
println(json.encode("texte"));
println(json.encode(None));
