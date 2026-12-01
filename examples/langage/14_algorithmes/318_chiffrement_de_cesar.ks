// Exemple 318 : Chiffrement de César
//
// Sortie attendue :
// erqmrxu oh prqgh
// bonjour le monde

func cesar(texte: str, decalage: int) -> str {
    let alphabet = "abcdefghijklmnopqrstuvwxyz";
    let r = "";
    for c in texte {
        let i = alphabet.index_of(c);
        if i < 0 {
            r = r + c;
        } else {
            r = r + alphabet[(i + decalage) % 26];
        }
    }
    return r;
}
let code = cesar("bonjour le monde", 3);
println(code);
println(cesar(code, 23));
