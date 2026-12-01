// Exemple 232 : Champ statique partagé
//
// Sortie attendue :
// 1 2 3
// 4

class Ticket {
    static let prochain: int = 1;
    let numero: int = 0;
    func initialize() {
        self.numero = Ticket.prochain;
        Ticket.prochain += 1;
    }
}
let a = new Ticket();
let b = new Ticket();
let c = new Ticket();
println("{} {} {}", a.numero, b.numero, c.numero);
println(Ticket.prochain);
