// Exemple 287 : Intervalles de caractères par code
//
// Sortie attendue :
// 4 -> enfant
// 13 -> adolescent
// 19 -> adolescent
// 20 -> adulte
// 64 -> adulte
// 65 -> senior

func tranche(age: int) -> str {
    match age {
        0..=12 => { return "enfant"; }
        13..=19 => { return "adolescent"; }
        20..=64 => { return "adulte"; }
        _ => { return "senior"; }
    }
}
for a in [4, 13, 19, 20, 64, 65] {
    println("{} -> {}", a, tranche(a));
}
