// Exemple 227 : Champs avec valeurs par défaut
//
// Sortie attendue :
// 2

class Compteur {
    let valeur: int = 0;
    func incrementer() {
        self.valeur += 1;
    }
}
let c = new Compteur();
c.incrementer();
c.incrementer();
println(c.valeur);
