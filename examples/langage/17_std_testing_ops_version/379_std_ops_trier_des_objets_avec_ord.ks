// Exemple 379 : std.ops : trier des objets avec Ord
//
// Sortie attendue :
// ["Bob", "Dan", "Ana", "Cleo"]

import std.ops { Ord };
class Eleve : Ord {
    let nom: str = "";
    let note: int = 0;
    func initialize(n: str, note: int) {
        self.nom = n;
        self.note = note;
    }
    func compare(autre: Eleve) -> int {
        return self.note - autre.note;
    }
}
let classe: List<Eleve> = [new Eleve("Ana", 14), new Eleve("Bob", 9), new Eleve("Cleo", 17), new Eleve("Dan", 11)];
let n = classe.size();
for i in range(n) {
    for j in range(n - i - 1) {
        if classe[j] > classe[j + 1] {
            let t = classe[j];
            classe[j] = classe[j + 1];
            classe[j + 1] = t;
        }
    }
}
println(classe.map(e => e.nom));
