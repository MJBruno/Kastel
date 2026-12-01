// Exemple 139 : Tests any et all
//
// Sortie attendue :
// true
// false
// true
// false

let l = [2, 4, 6, 7];
println(l.any(x => x % 2 == 1));
println(l.all(x => x % 2 == 0));
println(l.all(x => x > 0));
println([].any(x => true));
