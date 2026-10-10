// Exemple 429 : Gestion de stock
//
// Sortie attendue :
// Ok(70)
// Err(stock insuffisant pour ecrou)
// 70
// 0

class Stock {
    private let articles = {};
    func entrer(nom: str, qte: int) {
        self.articles[nom] = self.articles.get_or(nom, 0) + qte;
    }

    func sortir(nom: str, qte: int) -> Result<int, str> {
        let dispo = self.articles.get_or(nom, 0);
        if dispo < qte {
            return Err("stock insuffisant pour " + nom);
        }
        self.articles[nom] = dispo - qte;
        return Ok(dispo - qte);
    }

    func quantite(nom: str) -> int {
        return self.articles.get_or(nom, 0);
    }
}
let s = new Stock();
s.entrer("vis", 100);
s.entrer("ecrou", 40);
println(s.sortir("vis", 30));
println(s.sortir("ecrou", 50));
println(s.quantite("vis"));
println(s.quantite("clou"));
