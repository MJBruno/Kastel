// Exemple 044 : Secrets de format sur les chaînes
//
// Sortie attendue :
// --------Menu--------
// cafe            2.50
// the             1.80

let titre = "Menu";
println("{:-^20}", titre);
println("{:<10}{:>10}", "cafe", "2.50");
println("{:<10}{:>10}", "the", "1.80");
