// Exemple 104 : Fermeture avec compteur
//
// Sortie attendue :
// 1
// 2
// 3
// 1

func creer_compteur() {
    let n = 0;
    return func() {
        n += 1;
        return n;
    };
}
let a = creer_compteur();
let b = creer_compteur();
println(a());
println(a());
println(a());
println(b());
