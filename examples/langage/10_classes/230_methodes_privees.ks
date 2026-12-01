// Exemple 230 : Méthodes privées
//
// Sortie attendue :
// 7
// -1

class Calculatrice {
    private func verifier(n: int) -> bool {
        return n >= 0;
    }
    func racine_entiere(n: int) -> int {
        if !self.verifier(n) {
            return -1;
        }
        let r = 0;
        while (r + 1) * (r + 1) <= n {
            r += 1;
        }
        return r;
    }
}
let calc = new Calculatrice();
println(calc.racine_entiere(50));
println(calc.racine_entiere(-4));
