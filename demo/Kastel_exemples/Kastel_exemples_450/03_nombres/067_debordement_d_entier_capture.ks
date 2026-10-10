// Exemple 067 : Débordement d'entier capturé
//
// Sortie attendue :
// depassement detecte
// -9223372036854775808

let grand = 9223372036854775807;
try {
    let trop = grand + 1;
    println(trop);
} catch (e) {
    println("depassement detecte");
}
println(wrapping_add(grand, 1));
