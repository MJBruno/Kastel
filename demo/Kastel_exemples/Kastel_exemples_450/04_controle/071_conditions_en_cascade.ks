// Exemple 071 : Conditions en cascade
//
// Sortie attendue :
// 18 -> tres bien
// 15 -> bien
// 12 -> assez bien
// 10 -> passable
// 7 -> insuffisant

func mention(note) {
    if note >= 16 {
        return "tres bien";
    } else if note >= 14 {
        return "bien";
    } else if note >= 12 {
        return "assez bien";
    } else if note >= 10 {
        return "passable";
    }
    return "insuffisant";
}
for n in [18, 15, 12, 10, 7] {
    println("{} -> {}", n, mention(n));
}
