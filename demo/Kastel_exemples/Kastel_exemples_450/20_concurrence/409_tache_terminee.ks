// Exemple 409 : Tâche terminée
//
// Sortie attendue :
// fini
// true

func travail() -> str {
    return "fini";
}
let t = spawn(travail);
let r = t.join();
println(r);
println(t.is_done());
