// Exemple 279 : Énumération dans une classe
//
// Sortie attendue :
// false
// true
// false

enum Etat { Ouvert, Ferme }
class Porte {
    let etat: Etat = Etat.Ferme;
    func ouvrir() { self.etat = Etat.Ouvert; }
    func fermer() { self.etat = Etat.Ferme; }
    func est_ouverte() -> bool { return self.etat == Etat.Ouvert; }
}
let p = new Porte();
println(p.est_ouverte());
p.ouvrir();
println(p.est_ouverte());
p.fermer();
println(p.est_ouverte());
