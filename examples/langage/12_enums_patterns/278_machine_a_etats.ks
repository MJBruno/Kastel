// Exemple 278 : Machine à états
//
// Sortie attendue :
// Feu.Vert
// Feu.Orange
// Feu.Rouge
// Feu.Vert
// Feu.Orange

enum Feu { Vert, Orange, Rouge }
func suivant(f: Feu) -> Feu {
    match f {
        Feu.Vert => { return Feu.Orange; }
        Feu.Orange => { return Feu.Rouge; }
        Feu.Rouge => { return Feu.Vert; }
    }
}
let f = Feu.Vert;
for i in range(5) {
    println(f);
    f = suivant(f);
}
