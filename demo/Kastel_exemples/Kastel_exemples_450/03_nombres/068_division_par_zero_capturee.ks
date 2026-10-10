// Exemple 068 : Division par zéro capturée
//
// Sortie attendue :
// division par zero
// fin

try {
    let x = 10 / 0;
    println(x);
} catch (e) {
    println("division par zero");
}
println("fin");
