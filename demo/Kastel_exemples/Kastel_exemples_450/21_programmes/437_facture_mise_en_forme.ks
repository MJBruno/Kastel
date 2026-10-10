// Exemple 437 : Facture mise en forme
//
// Sortie attendue :
// Article       Qte        PU     Total
// Clavier         2     45.50     91.00
// Souris          3     19.90     59.70
// Cable HDMI      5      7.25     36.25
// -------------------------------------
// TOTAL                          186.95

let lignes = [("Clavier", 2, 45.5), ("Souris", 3, 19.9), ("Cable HDMI", 5, 7.25)];
println("{:<12}{:>5}{:>10}{:>10}", "Article", "Qte", "PU", "Total");
let total = 0.0;
for l in lignes {
    let t = l[1] * l[2];
    total += t;
    println("{:<12}{:>5}{:>10.2f}{:>10.2f}", l[0], l[1], l[2], t);
}
println("{}", "-".repeat(37));
println("{:<27}{:>10.2f}", "TOTAL", total);
