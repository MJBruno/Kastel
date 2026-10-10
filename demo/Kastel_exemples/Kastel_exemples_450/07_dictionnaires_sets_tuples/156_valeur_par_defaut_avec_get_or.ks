// Exemple 156 : Valeur par défaut avec get_or
//
// Sortie attendue :
// 5
// 0

let stock = { "pommes": 5 };
println(stock.get_or("pommes", 0));
println(stock.get_or("poires", 0));
