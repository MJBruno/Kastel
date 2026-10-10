// Exemple 415 : Compteur protégé par un mutex
//
// Sortie attendue :
// 500

let m = mutex();
let compteur = 0;
func incrementer(n: int) {
    for i in range(n) {
        m.lock();
        compteur += 1;
        m.unlock();
    }
}
let taches = [];
for i in range(5) {
    taches.add(spawn(incrementer, 100));
}
for t in taches {
    t.join();
}
println(compteur);
