// Exemple 048 : Découper un chemin
//
// Sortie attendue :
// fichier.txt
// fichier
// txt

let chemin = "dossier/sous/fichier.txt";
let parts = chemin.split("/");
println(parts.last());
let nom = parts.last();
let pos = nom.last_index_of(".");
println(nom.substring(0, pos));
println(nom.slice(pos + 1, nom.size()));
