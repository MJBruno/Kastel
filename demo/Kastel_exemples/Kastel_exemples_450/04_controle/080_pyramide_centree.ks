// Exemple 080 : Pyramide centrée
//
// Sortie attendue :
//    *
//   ***
//  *****
// *******

let n = 4;
for i in range(1, n + 1) {
    println(" ".repeat(n - i) + "*".repeat(2 * i - 1));
}
