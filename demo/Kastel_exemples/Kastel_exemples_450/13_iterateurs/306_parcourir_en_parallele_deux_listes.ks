// Exemple 306 : Parcourir en parallèle deux listes
//
// Sortie attendue :
// x1
// y2
// z3

let a = ["x", "y", "z"];
let b = [1, 2, 3];
let ia = a.iter();
let ib = b.iter();
while ia.has_next() && ib.has_next() {
    println("{}{}", ia.next(), ib.next());
}
