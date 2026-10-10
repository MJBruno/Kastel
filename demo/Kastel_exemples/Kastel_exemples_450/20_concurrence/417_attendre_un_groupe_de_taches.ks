// Exemple 417 : Attendre un groupe de tâches
//
// Sortie attendue :
// [1, 4, 9, 16]

let wg = wait_group();
let resultats = [];
func travail(n: int) {
    resultats.add(n * n);
    wg.done();
}
for i in range(1, 5) {
    wg.add(1);
    spawn(travail, i);
}
wg.wait();
resultats.sort();
println(resultats);
