// Exemple 122 : Fermetures indépendantes
//
// Sortie attendue :
// 1
// 11
// 21

let fonctions = [];
for i in range(3) {
    let k = i * 10;
    fonctions.add(() => k + 1);
}
for f in fonctions {
    println(f());
}
