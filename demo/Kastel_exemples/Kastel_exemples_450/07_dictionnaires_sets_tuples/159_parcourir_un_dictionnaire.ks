// Exemple 159 : Parcourir un dictionnaire
//
// Sortie attendue :
// cafe coute 2
// the coute 3
// chocolat coute 4

let prix = { "cafe": 2, "the": 3, "chocolat": 4 };
for nom in prix {
    println("{} coute {}", nom, prix[nom]);
}
