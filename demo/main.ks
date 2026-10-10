import std.http { get };

match get("http://web.facebook.com/?_rdc=1&_rdr#/") {
    Ok(response) => {
        println("Version : " + response.version);
        println("Statut : " + str(response.status));
        println("Message : " + response.reason);
        println("Taille du corps : " +
            str(response.body.size()) + " octets");

        println("En-têtes :");
        println(response.headers);
    }
    Err(error) => {
        println("Erreur HTTP : " + error.message);
    }
}
