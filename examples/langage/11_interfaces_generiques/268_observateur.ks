// Exemple 268 : Observateur
//
// Sortie attendue :
// recu : demarrage
// recu : arret
// ["demarrage", "arret"]

interface Ecouteur {
    func notifier(evenement: str);
}
class Affichage : Ecouteur {
    func notifier(evenement: str) { println("recu : {}", evenement); }
}
class Historique : Ecouteur {
    let evenements: List<str> = [];
    func notifier(evenement: str) { self.evenements.add(evenement); }
}
class Source {
    private let ecouteurs: List<Ecouteur> = [];
    func abonner(e: Ecouteur) { self.ecouteurs.add(e); }
    func emettre(evenement: str) {
        for e in self.ecouteurs {
            e.notifier(evenement);
        }
    }
}
let s = new Source();
let h = new Historique();
s.abonner(new Affichage());
s.abonner(h);
s.emettre("demarrage");
s.emettre("arret");
println(h.evenements);
