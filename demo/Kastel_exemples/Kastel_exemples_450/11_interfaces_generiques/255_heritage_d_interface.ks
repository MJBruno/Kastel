// Exemple 255 : Héritage d'interface
//
// Sortie attendue :
// abcdef

interface Lecteur {
    func lire() -> str;
}
interface LecteurEcrivain : Lecteur {
    func ecrire(s: str);
}
class Tampon : LecteurEcrivain {
    private let contenu: str = "";
    func lire() -> str { return self.contenu; }
    func ecrire(s: str) { self.contenu = self.contenu + s; }
}
let t = new Tampon();
t.ecrire("abc");
t.ecrire("def");
println(t.lire());
