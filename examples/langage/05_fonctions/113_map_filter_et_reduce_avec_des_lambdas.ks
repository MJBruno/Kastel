// Exemple 113 : Map, filter et reduce avec des lambdas
//
// Sortie attendue :
// [1, 4, 9, 16, 25, 36]
// [2, 4, 6]
// 21

let nombres = [1, 2, 3, 4, 5, 6];
let carres = nombres.map(x => x * x);
let pairs = nombres.filter(x => x % 2 == 0);
let total = nombres.reduce((acc, x) => acc + x, 0);
println(carres);
println(pairs);
println(total);
