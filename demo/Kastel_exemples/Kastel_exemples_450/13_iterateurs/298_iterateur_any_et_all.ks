// Exemple 298 : Itérateur : any et all
//
// Sortie attendue :
// true
// false

let l = [2, 4, 6, 9];
println(l.iter().any(x => x > 8));
println(l.iter().all(x => x % 2 == 0));
