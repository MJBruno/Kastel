// Exemple 266 : Visiteur simple
//
// Sortie attendue :
// 18
// 3

interface Visiteur {
    func visiter(n: int);
}
class Somme : Visiteur {
    let total: int = 0;
    func visiter(n: int) { self.total += n; }
}
class Compteur : Visiteur {
    let nb: int = 0;
    func visiter(n: int) { self.nb += 1; }
}
func parcourir(l: List<int>, v: Visiteur) {
    for x in l {
        v.visiter(x);
    }
}
let s = new Somme();
let c = new Compteur();
parcourir([5, 6, 7], s);
parcourir([5, 6, 7], c);
println(s.total);
println(c.nb);
