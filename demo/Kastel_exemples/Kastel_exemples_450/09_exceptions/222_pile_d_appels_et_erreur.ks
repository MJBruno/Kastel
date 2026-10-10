// Exemple 222 : Pile d'appels et erreur
//
// Sortie attendue :
// remonte depuis c : profond

func a() { b(); }
func b() { c(); }
func c() { throw "profond"; }
try {
    a();
} catch (e) {
    println("remonte depuis c : {}", e);
}
