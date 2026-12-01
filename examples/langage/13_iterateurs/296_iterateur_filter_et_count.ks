// Exemple 296 : Itérateur : filter et count
//
// Sortie attendue :
// 3
// [12, 7, 20]

let it = [5, 12, 7, 20, 3].iter().filter(x => x > 6);
println(it.count());
println([5, 12, 7, 20, 3].iter().filter(x => x > 6).to_list());
