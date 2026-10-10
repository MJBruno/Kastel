// Exemple 239 : Classe générique Boite
//
// Sortie attendue :
// 5
// 9
// coucou

class Boite<T> {
    private let contenu: Option<T> = None;
    func initialize(valeur: T) {
        self.contenu = Some(valeur);
    }
    func lire() -> T {
        return self.contenu.unwrap();
    }
    func remplacer(v: T) {
        self.contenu = Some(v);
    }
}
let b = new Boite<int>(5);
println(b.lire());
b.remplacer(9);
println(b.lire());
let s = new Boite<str>("coucou");
println(s.lire());
