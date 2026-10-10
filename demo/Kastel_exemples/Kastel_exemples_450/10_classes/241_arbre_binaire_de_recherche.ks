// Exemple 241 : Arbre binaire de recherche
//
// Sortie attendue :
// [20, 30, 35, 40, 50, 60, 70, 80]

class Arbre {
    let valeur: int = 0;
    let gauche: dynamic = None;
    let droite: dynamic = None;
    func initialize(v: int) {
        self.valeur = v;
    }
    func inserer(v: int) {
        if v < self.valeur {
            if self.gauche == None {
                self.gauche = new Arbre(v);
            } else {
                self.gauche.inserer(v);
            }
        } else {
            if self.droite == None {
                self.droite = new Arbre(v);
            } else {
                self.droite.inserer(v);
            }
        }
    }
    func parcours(sortie: List<int>) {
        if self.gauche != None {
            self.gauche.parcours(sortie);
        }
        sortie.add(self.valeur);
        if self.droite != None {
            self.droite.parcours(sortie);
        }
    }
}
let racine = new Arbre(50);
for v in [30, 70, 20, 40, 60, 80, 35] {
    racine.inserer(v);
}
let out = [];
racine.parcours(out);
println(out);
