// Exemple 218 : Erreur dans une boucle
//
// Sortie attendue :
// ignore : x
// ignore : y
// 40

let valeurs = ["10", "x", "30", "y"];
let total = 0;
for v in valeurs {
    try {
        total += v.to_int();
    } catch (e) {
        println("ignore : {}", v);
    }
}
println(total);
