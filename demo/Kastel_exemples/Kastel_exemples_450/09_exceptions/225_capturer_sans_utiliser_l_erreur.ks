// Exemple 225 : Capturer sans utiliser l'erreur
//
// Sortie attendue :
// ok = 2, ko = 2

let ok = 0;
let ko = 0;
for n in [4, 0, 2, 0] {
    try {
        let r = 100 / n;
        ok += 1;
    } catch (e) {
        ko += 1;
    }
}
println("ok = {}, ko = {}", ok, ko);
