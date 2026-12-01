// Exemple 205 : Cascade d'Option avec and_then
//
// Sortie attendue :
// Some(5)
// None

func moitie(n: int) -> Option<int> {
    return n % 2 == 0 ? Some(idiv(n, 2)) : None;
}
println(Some(40).and_then(moitie).and_then(moitie).and_then(moitie));
println(Some(40).and_then(moitie).and_then(moitie).and_then(moitie).and_then(moitie));
