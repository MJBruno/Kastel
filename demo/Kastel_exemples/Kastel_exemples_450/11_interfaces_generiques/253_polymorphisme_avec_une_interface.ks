// Exemple 253 : Polymorphisme avec une interface
//
// Sortie attendue :
// miaou
// meuh

interface Animal {
    func cri() -> str;
}
class Chat : Animal {
    func cri() -> str { return "miaou"; }
}
class Vache : Animal {
    func cri() -> str { return "meuh"; }
}
func faire_parler(a: Animal) {
    println(a.cri());
}
faire_parler(new Chat());
faire_parler(new Vache());
