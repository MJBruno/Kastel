// Exemple 226 : Une première classe
//
// Sortie attendue :
// Rex dit ouaf
// Rex

class Chien {
    let nom: str = "";
    func initialize(nom: str) {
        self.nom = nom;
    }
    func aboyer() -> str {
        return self.nom + " dit ouaf";
    }
}
let rex = new Chien("Rex");
println(rex.aboyer());
println(rex.nom);
