// Exemple 013 : Format avec largeur et alignement
//
// Sortie attendue :
// [    ab]
// [ab    ]
// [  ab  ]
// [**ab***]
// [00042]
// [   42]

println("[{:>6}]", "ab");
println("[{:<6}]", "ab");
println("[{:^6}]", "ab");
println("[{:*^7}]", "ab");
println("[{:05d}]", 42);
println("[{:>5d}]", 42);
