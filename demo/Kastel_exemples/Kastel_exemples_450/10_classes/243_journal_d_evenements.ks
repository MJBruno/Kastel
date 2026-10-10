// Exemple 243 : Journal d'événements
//
// Sortie attendue :
// [INFO] demarrage
// [WARN] disque presque plein
// [ERREUR] connexion perdue
// 3

class Journal {
    private let lignes: List<str> = [];
    func consigner(niveau: str, msg: str) {
        self.lignes.add(format("[{}] {}", niveau, msg));
    }
    func afficher() {
        for l in self.lignes {
            println(l);
        }
    }
    func nombre() -> int { return self.lignes.size(); }
}
let j = new Journal();
j.consigner("INFO", "demarrage");
j.consigner("WARN", "disque presque plein");
j.consigner("ERREUR", "connexion perdue");
j.afficher();
println(j.nombre());
