// Exemple 091 : Devinette avec bornes
//
// Sortie attendue :
// trouve 37 en 3 essais

let secret = 37;
let bas = 0;
let haut = 100;
let essais = 0;
while true {
    let milieu = idiv(bas + haut, 2);
    essais += 1;
    if milieu == secret {
        println("trouve {} en {} essais", milieu, essais);
        break;
    } else if milieu < secret {
        bas = milieu + 1;
    } else {
        haut = milieu - 1;
    }
}
