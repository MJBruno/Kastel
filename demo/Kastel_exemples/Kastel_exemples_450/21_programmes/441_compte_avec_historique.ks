// Exemple 441 : Compte avec historique
//
// Sortie attendue :
// Err(fonds insuffisants)
// depot       500.00
// retrait     120.50
// depot        30.00
// solde : 409.50

class Operation {
    let genre: str = "";
    let montant: float = 0.0;
    func initialize(t: str, m: float) { self.genre = t; self.montant = m; }
}
class Compte {
    private let solde: float = 0.0;
    private let historique: List<Operation> = [];
    func deposer(m: float) {
        self.solde += m;
        self.historique.add(new Operation("depot", m));
    }
    func retirer(m: float) -> Result<float, str> {
        if m > self.solde {
            return Err("fonds insuffisants");
        }
        self.solde -= m;
        self.historique.add(new Operation("retrait", m));
        return Ok(self.solde);
    }
    func releve() {
        for o in self.historique {
            println("{:<8}{:>10.2f}", o.genre, o.montant);
        }
        println("solde : {:.2f}", self.solde);
    }
}
let c = new Compte();
c.deposer(500.0);
c.retirer(120.5);
println(c.retirer(1000.0));
c.deposer(30.0);
c.releve();
