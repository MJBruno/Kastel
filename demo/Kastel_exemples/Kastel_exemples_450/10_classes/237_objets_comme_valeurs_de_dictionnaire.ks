// Exemple 237 : Objets comme valeurs de dictionnaire
//
// Sortie attendue :
// 15
// 7

class Joueur {
    let score: int = 0;
    func marquer(n: int) {
        self.score += n;
    }
}
let joueurs = { "ana": new Joueur(), "bob": new Joueur() };
joueurs["ana"].marquer(10);
joueurs["bob"].marquer(7);
joueurs["ana"].marquer(5);
println(joueurs["ana"].score);
println(joueurs["bob"].score);
