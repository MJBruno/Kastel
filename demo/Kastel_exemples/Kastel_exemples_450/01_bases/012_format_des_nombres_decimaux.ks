// Exemple 012 : Format des nombres décimaux
//
// Sortie attendue :
// 3.14
// 3.1416
//     3.14|
// 2

let x = 3.14159265;
println("{:.2f}", x);
println("{:.4f}", x);
println("{:8.2f}|", x);
println("{:.0f}", 2.5);
