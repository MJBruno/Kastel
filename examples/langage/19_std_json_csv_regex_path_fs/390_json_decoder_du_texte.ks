// Exemple 390 : JSON : décoder du texte
//
// Sortie attendue :
// 1
// [true, None, 2.5]
// ok
// true

import std.json;
let r = json.decode("{\"x\": 1, \"y\": [true, null, 2.5], \"z\": \"ok\"}");
let d = r.unwrap();
println(d["x"]);
println(d["y"]);
println(d["z"]);
println(json.decode("{ pas du json").is_err());
