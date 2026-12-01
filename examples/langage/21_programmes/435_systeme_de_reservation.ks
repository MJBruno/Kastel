// Exemple 435 : Système de réservation
//
// Sortie attendue :
// Ana : ok, reste 1
// Bob : ok, reste 0
// Ana : refus (Ana a deja reserve)
// Cleo : refus (salle complete)

class Salle {
    private let places: int = 0;
    private let reservees: List<str> = [];
    func initialize(p: int) { self.places = p; }

    func reserver(nom: str) -> Result<int, str> {
        if self.reservees.contains(nom) {
            return Err(nom + " a deja reserve");
        }
        if self.reservees.size() >= self.places {
            return Err("salle complete");
        }
        self.reservees.add(nom);
        return Ok(self.places - self.reservees.size());
    }
}
let s = new Salle(2);
for n in ["Ana", "Bob", "Ana", "Cleo"] {
    match s.reserver(n) {
        Ok(reste) => println("{} : ok, reste {}", n, reste),
        Err(m) => println("{} : refus ({})", n, m),
    }
}
