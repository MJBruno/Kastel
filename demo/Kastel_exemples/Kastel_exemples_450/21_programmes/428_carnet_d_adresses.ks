// Exemple 428 : Carnet d'adresses
//
// Sortie attendue :
// Bob : 0611223344
// true
// 2

class Contact {
    let nom: str = "";
    let telephone: str = "";
    func initialize(nom: str, tel: str) {
        self.nom = nom;
        self.telephone = tel;
    }
}
class Carnet {
    private let contacts = {};
    func ajouter(c: Contact) {
        self.contacts[c.nom] = c;
    }
    func chercher(nom: str) -> Option<Contact> {
        if self.contacts.contains(nom) {
            return Some(self.contacts[nom]);
        }
        return None;
    }
    func taille() -> int { return self.contacts.size(); }
}
let carnet = new Carnet();
carnet.ajouter(new Contact("Ana", "0601020304"));
carnet.ajouter(new Contact("Bob", "0611223344"));
match carnet.chercher("Bob") {
    Some(c) => println("{} : {}", c.nom, c.telephone),
    None => println("introuvable"),
}
println(carnet.chercher("Zoe").is_none());
println(carnet.taille());
