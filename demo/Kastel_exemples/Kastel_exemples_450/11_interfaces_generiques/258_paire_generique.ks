// Exemple 258 : Paire générique
//
// Sortie attendue :
// un
// 1

class Paire<A, B> {
    let gauche: A;
    let droite: B;
    func initialize(a: A, b: B) {
        self.gauche = a;
        self.droite = b;
    }
    func inverser() -> Paire<B, A> {
        return new Paire<B, A>(self.droite, self.gauche);
    }
}
let p = new Paire<int, str>(1, "un");
let q = p.inverser();
println(q.gauche);
println(q.droite);
