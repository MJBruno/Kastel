// Exemple 229 : Champs privés et accesseurs
//
// Sortie attendue :
// 75

class Compte {
    private let solde: int = 0;
    func initialize(initial: int) {
        self.solde = initial;
    }
    func deposer(n: int) {
        self.solde += n;
    }
    func consulter() -> int {
        return self.solde;
    }
}
let c = new Compte(50);
c.deposer(25);
println(c.consulter());
