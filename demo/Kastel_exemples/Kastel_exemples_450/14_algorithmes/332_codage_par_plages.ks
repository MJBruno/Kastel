// Exemple 332 : Codage par plages
//
// Sortie attendue :
// 3a1b2c4d
// 1a1b1c
//

func rle(s: str) -> str {
    if s.is_empty() {
        return "";
    }
    let r = "";
    let courant = s[0];
    let n = 1;
    for i in range(1, s.size()) {
        if s[i] == courant {
            n += 1;
        } else {
            r = r + str(n) + courant;
            courant = s[i];
            n = 1;
        }
    }
    return r + str(n) + courant;
}
println(rle("aaabccdddd"));
println(rle("abc"));
println(rle(""));
