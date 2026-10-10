// Exemple 083 : Match avec intervalles
//
// Sortie attendue :
// 5 : enfant
// 15 : ado
// 30 : adulte
// 70 : senior

func categorie(age) {
    match age {
        0..13 => { return "enfant"; }
        13..18 => { return "ado"; }
        18..65 => { return "adulte"; }
        _ => { return "senior"; }
    }
}
for a in [5, 15, 30, 70] {
    println("{} : {}", a, categorie(a));
}
