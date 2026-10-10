// Exemple 240 : Liste chaînée
//
// Sortie attendue :
// [1, 2, 3]

class Noeud {
    let valeur: int = 0;
    let suivant: dynamic = None;
    func initialize(v: int) {
        self.valeur = v;
    }
}
class ListeChainee {
    private let tete: dynamic = None;
    func ajouter_devant(v: int) {
        let n = new Noeud(v);
        n.suivant = self.tete;
        self.tete = n;
    }
    func afficher() {
        let courant = self.tete;
        let out = [];
        while courant != None {
            out.add(courant.valeur);
            courant = courant.suivant;
        }
        println(out);
    }
}
let l = new ListeChainee();
l.ajouter_devant(3);
l.ajouter_devant(2);
l.ajouter_devant(1);
l.afficher();
