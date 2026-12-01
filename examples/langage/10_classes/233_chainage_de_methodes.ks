// Exemple 233 : Chaînage de méthodes
//
// Sortie attendue :
// un deux trois

class Constructeur {
    let morceaux: List<str> = [];
    func ajouter(s: str) -> Constructeur {
        self.morceaux.add(s);
        return self;
    }
    func resultat() -> str {
        return self.morceaux.join(" ");
    }
}
let r = new Constructeur().ajouter("un").ajouter("deux").ajouter("trois").resultat();
println(r);
