// Exemple 076 : Break et continue
//
// Sortie attendue :
// 1
// 3
// 5
// 7

for i in range(1, 10) {
    if i % 2 == 0 {
        continue;
    }
    if i > 7 {
        break;
    }
    println(i);
}
