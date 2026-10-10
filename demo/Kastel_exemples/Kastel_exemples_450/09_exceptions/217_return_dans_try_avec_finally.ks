// Exemple 217 : Return dans try avec finally
//
// Sortie attendue :
// finally execute
// 1

func f() -> int {
    try {
        return 1;
    } finally {
        println("finally execute");
    }
}
println(f());
