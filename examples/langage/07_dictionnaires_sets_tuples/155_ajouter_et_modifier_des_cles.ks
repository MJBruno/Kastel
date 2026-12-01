// Exemple 155 : Ajouter et modifier des clés
//
// Sortie attendue :
// {"a": 10, "b": 2}
// true
// false

let d = {};
d["a"] = 1;
d.set("b", 2);
d["a"] = 10;
println(d);
println(d.contains("b"));
println(d.contains("z"));
