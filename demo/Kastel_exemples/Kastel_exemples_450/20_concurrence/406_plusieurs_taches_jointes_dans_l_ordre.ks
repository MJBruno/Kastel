// Exemple 406 : Plusieurs tâches jointes dans l'ordre
//
// Sortie attendue :
// [1, 4, 9, 16, 25]

func carre(n: int) -> int {
    return n * n;
}
let taches = [];
for i in range(1, 6) {
    taches.add(spawn(carre, i));
}
let resultats = [];
for t in taches {
    resultats.add(t.join());
}
println(resultats);
