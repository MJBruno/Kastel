// Exemple 115 : Fonction de rappel répétée
//
// Sortie attendue :
// tour 0
// tour 1
// tour 2
// [0, 10, 20, 30]

func repeter(n: int, action) {
    for i in range(n) {
        action(i);
    }
}
repeter(3, i => println("tour {}", i));
let cumul = [];
repeter(4, i => cumul.add(i * 10));
println(cumul);
