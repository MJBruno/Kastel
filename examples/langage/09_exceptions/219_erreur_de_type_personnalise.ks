// Exemple 219 : Erreur de type personnalisé
//
// Sortie attendue :
// [404] introuvable

class ErreurMetier {
    let code: int = 0;
    let texte: str = "";
    func initialize(code: int, texte: str) {
        self.code = code;
        self.texte = texte;
    }
    func decrire() -> str {
        return format("[{}] {}", self.code, self.texte);
    }
}
try {
    throw new ErreurMetier(404, "introuvable");
} catch (e) {
    println(e.decrire());
}
