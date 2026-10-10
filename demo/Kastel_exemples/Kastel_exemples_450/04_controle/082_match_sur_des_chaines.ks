// Exemple 082 : Match sur des chaînes
//
// Sortie attendue :
// arret

let commande = "stop";
match commande {
    "start" => println("demarrage"),
    "stop" => println("arret"),
    _ => println("inconnue"),
}
