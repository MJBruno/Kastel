// Exemple 448 : Tableau de bord de notes
//
// Sortie attendue :
// Nom       Moy. Mention
// Ana      15.00       B
// Bob      10.00       P
// Cleo     18.00      TB

import std.statistics;
let eleves = { "Ana": [14.0, 16.0, 15.0], "Bob": [9.0, 11.0, 10.0], "Cleo": [18.0, 17.0, 19.0] };
println("{:<6}{:>8}{:>8}", "Nom", "Moy.", "Mention");
for nom in eleves {
    let m = statistics.mean(eleves[nom]).unwrap();
    let mention = m >= 16.0 ? "TB" : (m >= 12.0 ? "B" : "P");
    println("{:<6}{:>8.2f}{:>8}", nom, m, mention);
}
