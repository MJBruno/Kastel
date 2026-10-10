// Exemple 420 : Dormir dans des tâches
//
// Sortie attendue :
// ["rapide", "moyen", "lent"]

let ordre = [];
func dormir(nom: str, ms: int) {
    sleep(ms);
    ordre.add(nom);
}
let a = spawn(dormir, "lent", 60);
let b = spawn(dormir, "rapide", 10);
let c = spawn(dormir, "moyen", 30);
a.join();
b.join();
c.join();
println(ordre);
