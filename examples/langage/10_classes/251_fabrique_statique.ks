// Exemple 251 : Fabrique statique
//
// Sortie attendue :
// invite false
// root true

class Utilisateur {
    let nom: str = "";
    let admin: bool = false;
    func initialize(nom: str, admin: bool) {
        self.nom = nom;
        self.admin = admin;
    }
    static func invite() -> Utilisateur {
        return new Utilisateur("invite", false);
    }
    static func administrateur(nom: str) -> Utilisateur {
        return new Utilisateur(nom, true);
    }
}
let a = Utilisateur.invite();
let b = Utilisateur.administrateur("root");
println("{} {}", a.nom, a.admin);
println("{} {}", b.nom, b.admin);
