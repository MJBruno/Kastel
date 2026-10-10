// Exemple 236 : Objets dans une liste
//
// Sortie attendue :
// total : 8.60
// ["pain", "lait", "miel"]

class Produit {
    let nom: str = "";
    let prix: float = 0.0;
    func initialize(nom: str, prix: float) {
        self.nom = nom;
        self.prix = prix;
    }
}
let panier = [new Produit("pain", 1.2), new Produit("lait", 0.9), new Produit("miel", 6.5)];
let total = 0.0;
for p in panier {
    total += p.prix;
}
println("total : {:.2f}", total);
println(panier.map(p => p.nom));
