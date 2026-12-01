// Exemple 423 : Fan-in de plusieurs travailleurs
//
// Sortie attendue :
// [1, 4, 9, 16, 25]

let ch = channel<int>();
func travailleur(id: int) {
    ch.send(id * id);
}
for i in range(1, 6) {
    spawn(travailleur, i);
}
let recus = [];
for i in range(5) {
    recus.add(ch.recv());
}
recus.sort();
println(recus);
