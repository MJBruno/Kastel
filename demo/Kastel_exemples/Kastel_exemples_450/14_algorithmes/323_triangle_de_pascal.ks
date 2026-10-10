// Exemple 323 : Triangle de Pascal
//
// Sortie attendue :
// 1
// 1 1
// 1 2 1
// 1 3 3 1
// 1 4 6 4 1
// 1 5 10 10 5 1

let n = 6;
let ligne = [1];
for i in range(n) {
    println(ligne.join(" "));
    let suivante = [1];
    for j in range(1, ligne.size()) {
        suivante.add(ligne[j - 1] + ligne[j]);
    }
    suivante.add(1);
    ligne = suivante;
}
