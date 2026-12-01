// Exemple 392 : JSON : lire un chemin
//
// Sortie attendue :
// Some(kastel)
// Some(1)
// None

import std.json;
let d = json.decode("{\"app\": {\"nom\": \"kastel\", \"version\": {\"majeure\": 1}}}").unwrap();
println(json.get_path(d, "app.nom"));
println(json.get_path(d, "app.version.majeure"));
println(json.get_path(d, "app.absent"));
