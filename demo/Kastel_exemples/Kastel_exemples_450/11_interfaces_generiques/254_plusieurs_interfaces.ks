// Exemple 254 : Plusieurs interfaces
//
// Sortie attendue :
// Zoe
// Bonjour, je suis Zoe

interface Nommable {
    func nom() -> str;
}
interface Salueur {
    func saluer() -> str;
}
class Personne : Nommable, Salueur {
    let n: str = "";
    func initialize(n: str) { self.n = n; }
    func nom() -> str { return self.n; }
    func saluer() -> str { return "Bonjour, je suis " + self.n; }
}
let p = new Personne("Zoe");
println(p.nom());
println(p.saluer());
