// Exemple 238 : Compte bancaire avec erreurs
//
// Sortie attendue :
// refuse : solde insuffisant
// 70.00

class Compte {
    private let solde: float = 0.0;
    func deposer(m: float) {
        if m <= 0.0 {
            throw "montant invalide";
        }
        self.solde += m;
    }
    func retirer(m: float) {
        if m > self.solde {
            throw "solde insuffisant";
        }
        self.solde -= m;
    }
    func solde_actuel() -> float {
        return self.solde;
    }
}
let c = new Compte();
c.deposer(100.0);
c.retirer(30.0);
try {
    c.retirer(500.0);
} catch (e) {
    println("refuse : {}", e);
}
println("{:.2f}", c.solde_actuel());
