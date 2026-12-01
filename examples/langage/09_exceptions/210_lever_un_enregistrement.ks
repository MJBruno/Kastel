// Exemple 210 : Lever un enregistrement
//
// Sortie attendue :
// 400 : age invalide

func valider(age: int) {
    if age < 0 {
        throw { code: 400, message: "age invalide" };
    }
}
try {
    valider(-3);
} catch (e) {
    println("{} : {}", e.code, e.message);
}
