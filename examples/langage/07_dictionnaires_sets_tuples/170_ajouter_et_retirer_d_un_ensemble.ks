// Exemple 170 : Ajouter et retirer d'un ensemble
//
// Sortie attendue :
// true
// true
// false
// true
// false
// {1}

let s = Set();
println(s.add(1));
println(s.add(2));
println(s.add(1));
println(s.remove(2));
println(s.remove(9));
println(s);
