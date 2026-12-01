// Exemple 160 : Parcourir les paires
//
// Sortie attendue :
// France -> Paris
// Italie -> Rome

let capitales = { "France": "Paris", "Italie": "Rome" };
for e in capitales.entries() {
    println("{} -> {}", e[0], e[1]);
}
