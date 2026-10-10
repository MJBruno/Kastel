// Exemple 447 : Distributeur automatique
//
// Sortie attendue :
// inserez de l'argent
// il manque 1
// distribue, reste 2
// distribue, reste 0
// inserez de l'argent

enum Etat { Attente, Credit, Distribution }
class Distributeur {
    private let etat: Etat = Etat.Attente;
    private let credit: int = 0;
    func inserer(pieces: int) {
        self.credit += pieces;
        self.etat = Etat.Credit;
    }
    func choisir(prix: int) -> str {
        if self.etat == Etat.Attente {
            return "inserez de l'argent";
        }
        if self.credit < prix {
            return "il manque " + str(prix - self.credit);
        }
        self.credit -= prix;
        self.etat = self.credit > 0 ? Etat.Credit : Etat.Attente;
        return "distribue, reste " + str(self.credit);
    }
}
let d = new Distributeur();
println(d.choisir(2));
d.inserer(1);
println(d.choisir(2));
d.inserer(3);
println(d.choisir(2));
println(d.choisir(2));
println(d.choisir(2));
