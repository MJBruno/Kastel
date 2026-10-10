// Exemple 269 : Commande avec annulation
//
// Sortie attendue :
// [1, 2]
// [1]

interface Commande {
    func executer();
    func annuler();
}
class Ajouter : Commande {
    private let cible: List<int> = [];
    private let valeur: int = 0;
    func initialize(cible: List<int>, v: int) {
        self.cible = cible;
        self.valeur = v;
    }
    func executer() { self.cible.add(self.valeur); }
    func annuler() { self.cible.pop(); }
}
let donnees: List<int> = [];
let c1 = new Ajouter(donnees, 1);
let c2 = new Ajouter(donnees, 2);
c1.executer();
c2.executer();
println(donnees);
c2.annuler();
println(donnees);
