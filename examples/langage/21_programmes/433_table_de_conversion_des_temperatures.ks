// Exemple 433 : Table de conversion des températures
//
// Sortie attendue :
//  Celsius    Fahr.
//      -10     14.0
//        0     32.0
//       10     50.0
//       20     68.0
//       30     86.0
//       40    104.0

println("{:>8} {:>8}", "Celsius", "Fahr.");
for c in range(-10, 41, 10) {
    let f = c * 9.0 / 5.0 + 32.0;
    println("{:>8} {:>8.1f}", c, f);
}
