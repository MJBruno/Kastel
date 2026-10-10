// Exemple 224 : Valeur par défaut en cas d'erreur
//
// Sortie attendue :
// 8080
// 0

func lire(d, cle: str, defaut: int) -> int {
    try {
        return d[cle];
    } catch (e) {
        return defaut;
    }
}
let conf = { "port": 8080 };
println(lire(conf, "port", 80));
println(lire(conf, "debug", 0));
