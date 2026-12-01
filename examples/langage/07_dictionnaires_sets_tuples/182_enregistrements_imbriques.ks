// Exemple 182 : Enregistrements imbriqués
//
// Sortie attendue :
// Lyon
// {ville: "Lyon", cp: 69001}

let entreprise = {
    nom: "Kastel SA",
    adresse: { ville: "Lyon", cp: 69000 }
};
println(entreprise.adresse.ville);
entreprise.adresse.cp = 69001;
println(entreprise.adresse);
