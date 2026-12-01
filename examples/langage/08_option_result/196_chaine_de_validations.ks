// Exemple 196 : Chaîne de validations
//
// Sortie attendue :
// age valide : 30
// refuse : age negatif
// refuse : age irrealiste

func verifier_age(age: int) -> Result<int, str> {
    if age < 0 {
        return Err("age negatif");
    }
    if age > 150 {
        return Err("age irrealiste");
    }
    return Ok(age);
}
for a in [30, -5, 200] {
    match verifier_age(a) {
        Ok(v) => println("age valide : {}", v),
        Err(m) => println("refuse : {}", m),
    }
}
