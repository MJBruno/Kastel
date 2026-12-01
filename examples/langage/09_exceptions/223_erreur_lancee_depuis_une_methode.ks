// Exemple 223 : Erreur lancée depuis une méthode
//
// Sortie attendue :
// 70
// fonds insuffisants
// 70

class Compte {
    let solde: int = 0;
    func initialize(s: int) { self.solde = s; }
    func retirer(n: int) {
        if n > self.solde {
            throw "fonds insuffisants";
        }
        self.solde -= n;
    }
}
let c = new Compte(100);
c.retirer(30);
println(c.solde);
try {
    c.retirer(500);
} catch (e) {
    println(e);
}
println(c.solde);
