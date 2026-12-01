// Exemple 275 : Match sur une énumération
//
// Sortie attendue :
// haut
// gauche

enum Direction { Nord, Sud, Est, Ouest }
func vers_texte(d: Direction) -> str {
    match d {
        Direction.Nord => { return "haut"; }
        Direction.Sud => { return "bas"; }
        Direction.Est => { return "droite"; }
        Direction.Ouest => { return "gauche"; }
    }
}
println(vers_texte(Direction.Nord));
println(vers_texte(Direction.Ouest));
