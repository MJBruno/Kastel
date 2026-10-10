// Exemple 165 : Dictionnaire imbriqué
//
// Sortie attendue :
// 15
// {"nom": "Ana", "notes": {"maths": 15, "art": 18}}

let eleve = { "nom": "Ana", "notes": { "maths": 15, "art": 17 } };
println(eleve["notes"]["maths"]);
eleve["notes"]["art"] = 18;
println(eleve);
