// Exemple 404 : Lancer une tâche et attendre son résultat
//
// Sortie attendue :
// 5050

func calcul() -> int {
    let s = 0;
    for i in range(1, 101) {
        s += i;
    }
    return s;
}
let t = spawn(calcul);
println(t.join());
