// Exemple 093 : Année bissextile
//
// Sortie attendue :
// 1900 : false
// 2000 : true
// 2024 : true
// 2025 : false

func bissextile(a) {
    return (a % 4 == 0 && a % 100 != 0) || a % 400 == 0;
}
for a in [1900, 2000, 2024, 2025] {
    println("{} : {}", a, bissextile(a));
}
