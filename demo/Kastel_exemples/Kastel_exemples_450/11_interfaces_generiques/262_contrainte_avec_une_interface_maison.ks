// Exemple 262 : Contrainte avec une interface maison
//
// Sortie attendue :
// Voici un livre
// Voici un stylo

interface Descriptible {
    func decrire() -> str;
}
class Livre : Descriptible {
    func decrire() -> str { return "un livre"; }
}
class Stylo : Descriptible {
    func decrire() -> str { return "un stylo"; }
}
func presenter<T: Descriptible>(x: T) -> str {
    return "Voici " + x.decrire();
}
println(presenter(new Livre()));
println(presenter(new Stylo()));
