// Exemple 438 : File de tâches par priorité
//
// Sortie attendue :
// Priorite.Haute : alerte
// Priorite.Haute : incident
// Priorite.Normale : rapport
// Priorite.Basse : sauvegarde

enum Priorite { Basse, Normale, Haute }
class Tache {
    let nom: str = "";
    let priorite: Priorite = Priorite.Normale;
    func initialize(nom: str, p: Priorite) {
        self.nom = nom;
        self.priorite = p;
    }
}
let taches: List<Tache> = [];
taches.add(new Tache("sauvegarde", Priorite.Basse));
taches.add(new Tache("alerte", Priorite.Haute));
taches.add(new Tache("rapport", Priorite.Normale));
taches.add(new Tache("incident", Priorite.Haute));
for niveau in [Priorite.Haute, Priorite.Normale, Priorite.Basse] {
    for t in taches {
        if t.priorite == niveau {
            println("{} : {}", niveau, t.nom);
        }
    }
}
