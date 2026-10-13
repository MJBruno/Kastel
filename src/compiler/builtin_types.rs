//! Contrats statiques des fonctions natives et intrinsèques de Kastel.
//!
//! Ce module est la source de vérité des contrats de la surface native :
//! noms, signatures et mode d'enregistrement.
//!
//! Les implémentations Rust restent dans `stdlib::*` et le runtime conserve
//! la responsabilité d'enregistrer les pointeurs de fonction. En revanche,
//! le compilateur ne maintient plus une seconde liste de noms :
//! `stdlib::register_compiler_natives` dérive directement de cette table.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::types::{FunctionType, GenericConstraint, Type};

/// Mode d'exposition d'un symbole natif.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeKind {
    /// Fonction réellement enregistrée dans les globals du runtime.
    Runtime,
    /// Fonction intrinsèque compilée directement en bytecode.
    Intrinsic(Intrinsic),
}

/// Sémantique spéciale d'appel d'une native.
///
/// La plupart des natives suivent leur `Type::Function` tel quel. Quelques
/// fonctions historiques ont toutefois une surface à arité variable ou un
/// résultat dépendant des arguments. Leur comportement particulier est déclaré
/// ici afin d'éviter que le TypeChecker ne traite leurs noms comme des exceptions
/// indépendantes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeCallBehavior {
    /// Appel standard : la signature/les règles générales suffisent.
    Standard,
    /// `Set(a, b, ...)` déduit `Set<T>` à partir des éléments fournis.
    SetConstructor,
    /// Le constructeur interne de canal déduit `Channel<T>`.
    ChannelConstructor,
    /// `range(...)` retourne toujours le type statique `Range`.
    RangeConstructor,
    /// `process_run(...)` accepte un délai optionnel en millisecondes.
    ProcessRun,
}

/// Cardinalité d'appel d'une fonction native ou intrinsèque.
///
/// `FunctionType` décrit les types des paramètres lorsqu'une signature fixe
/// est possible. `Arity` complète ce modèle pour les API dont le nombre
/// d'arguments varie sans pour autant rendre leur contrat statique
/// complètement dynamique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arity {
    Exact(usize),
    Range { min: usize, max: usize },
    AtLeast(usize),
}

impl Arity {
    pub const fn accepts(self, found: usize) -> bool {
        match self {
            Self::Exact(expected) => found == expected,
            Self::Range { min, max } => found >= min && found <= max,
            Self::AtLeast(min) => found >= min,
        }
    }

    /// Valeur historique à utiliser avec `WrongArgumentCount`.
    /// Pour une plage, on fournit la borne la plus proche de la valeur
    /// invalide afin de conserver l'erreur existante sans inventer une
    /// nouvelle représentation de diagnostic.
    pub const fn expected_for(self, found: usize) -> usize {
        match self {
            Self::Exact(expected) => expected,
            Self::Range { min, max } => {
                if found < min {
                    min
                } else {
                    max
                }
            }
            Self::AtLeast(min) => min,
        }
    }
}

/// Intrinsèques du langage pris en charge directement par le compilateur/VM.
///
/// Leur nom et leur identité sémantique sont centralisés ici afin d'éviter de
/// dupliquer des chaînes magiques dans le compilateur et le vérificateur de types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intrinsic {
    Spawn,
    Yield,
    Sleep,
    Select,
}
#[allow(dead_code)]
impl Intrinsic {
    /// Nom public historique, utilisé dans les diagnostics.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Spawn => "spawn",
            Self::Yield => "yield",
            Self::Sleep => "sleep",
            Self::Select => "select",
        }
    }

    /// Symbole interne de compilation. Seul `yield` reste public globalement ;
    /// les autres intrinsèques sont appelés par les wrappers de `std.thread`.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Spawn => "__kastel_thread_spawn",
            Self::Yield => "yield",
            Self::Sleep => "__kastel_thread_sleep",
            Self::Select => "__kastel_thread_select",
        }
    }

    pub const fn all() -> [Self; 4] {
        [Self::Spawn, Self::Yield, Self::Sleep, Self::Select]
    }
}

/// Contrat complet d'une fonction native/intrinsèque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeSpec {
    pub name: &'static str,
    pub ty: Type,
    pub kind: NativeKind,
    pub arity: Arity,
    pub behavior: NativeCallBehavior,
}

impl NativeSpec {
    /// Nom lisible à montrer dans les diagnostics ; les clés internes restent
    /// privées à l'implémentation afin de ne pas devenir l'API globale.
    pub fn public_name(&self) -> &'static str {
        match self.name {
            "__kastel_thread_spawn" => "spawn",
            "__kastel_thread_sleep" => "sleep",
            "__kastel_thread_select" => "select",
            "__kastel_sync_channel" => "channel",
            "__kastel_sync_mutex" => "mutex",
            "__kastel_sync_semaphore" => "semaphore",
            "__kastel_sync_wait_group" => "wait_group",
            "__kastel_sync_barrier" => "barrier",
            "__kastel_sync_rwlock" => "rwlock",
            "__kastel_sync_event" => "event",
            "__kastel_sync_condvar" => "condvar",
            _ => self.name,
        }
    }
}

fn function(params: &[Type], return_type: Type) -> Type {
    Type::Function(FunctionType {
        generic_params: Vec::new(),
        is_async: false,
        generic_constraints: Vec::<(String, Vec<GenericConstraint>)>::new(),
        params: params.to_vec(),
        return_type: Box::new(return_type),
    })
}

fn unary(argument: Type, result: Type) -> Type {
    function(&[argument], result)
}

fn binary(left: Type, right: Type, result: Type) -> Type {
    function(&[left, right], result)
}

fn generic_function(params: &[Type], return_type: Type, generic_params: &[&str]) -> Type {
    Type::Function(FunctionType {
        generic_params: generic_params
            .iter()
            .map(|name| (*name).to_string())
            .collect(),
        is_async: false,
        generic_constraints: Vec::new(),
        params: params.to_vec(),
        return_type: Box::new(return_type),
    })
}

fn runtime(name: &'static str, ty: Type) -> NativeSpec {
    let arity = match &ty {
        Type::Function(signature) => Arity::Exact(signature.params.len()),
        _ => panic!("la native `{name}` doit fournir une arité explicite via runtime_with_arity"),
    };

    NativeSpec {
        name,
        ty,
        kind: NativeKind::Runtime,
        arity,
        behavior: NativeCallBehavior::Standard,
    }
}

fn runtime_with_arity(name: &'static str, ty: Type, arity: Arity) -> NativeSpec {
    NativeSpec {
        name,
        ty,
        kind: NativeKind::Runtime,
        arity,
        behavior: NativeCallBehavior::Standard,
    }
}

fn runtime_with_behavior(
    name: &'static str,
    ty: Type,
    arity: Arity,
    behavior: NativeCallBehavior,
) -> NativeSpec {
    NativeSpec {
        name,
        ty,
        kind: NativeKind::Runtime,
        arity,
        behavior,
    }
}

fn intrinsic(kind: Intrinsic, ty: Type) -> NativeSpec {
    let arity = match &ty {
        Type::Function(signature) => Arity::Exact(signature.params.len()),
        _ => panic!(
            "l'intrinsèque `{}` doit fournir une arité explicite via intrinsic_with_arity",
            kind.name()
        ),
    };

    NativeSpec {
        name: kind.symbol(),
        ty,
        kind: NativeKind::Intrinsic(kind),
        arity,
        behavior: NativeCallBehavior::Standard,
    }
}

fn intrinsic_with_arity(kind: Intrinsic, ty: Type, arity: Arity) -> NativeSpec {
    NativeSpec {
        name: kind.symbol(),
        ty,
        kind: NativeKind::Intrinsic(kind),
        arity,
        behavior: NativeCallBehavior::Standard,
    }
}

/// Liste canonique des contrats natifs de Kastel.
///
/// Cette liste doit rester la seule déclaration statique des noms de natives.
/// Les modules de `stdlib` contiennent uniquement les implémentations Rust.
fn build_specs() -> Vec<NativeSpec> {
    use Type::*;

    let mut specs = Vec::with_capacity(192);

    // I/O. Les types d'arguments restent dynamiques, mais l'arité fait partie
    // du contrat statique et est contrôlée avant l'exécution.
    specs.push(runtime_with_arity("print", Dynamic, Arity::AtLeast(1)));
    specs.push(runtime_with_arity("println", Dynamic, Arity::AtLeast(1)));
    specs.push(runtime_with_arity(
        "input",
        Dynamic,
        Arity::Range { min: 0, max: 1 },
    ));

    // `Set(a, b, c)` : arité variable. Le TypeChecker déduit le type
    // `Set<T>` du résultat à partir des arguments.
    specs.push(runtime_with_behavior(
        "Set",
        Dynamic,
        Arity::AtLeast(0),
        NativeCallBehavior::SetConstructor,
    ));

    // Concurrence. Ces quatre symboles sont des intrinsèques du VM et ne sont
    // donc pas enregistrés comme NativeFunction dans les globals runtime.
    specs.push(intrinsic_with_arity(
        Intrinsic::Spawn,
        Dynamic,
        Arity::AtLeast(1),
    ));
    // `sync.channel()` est non borné, `sync.channel(n)` est borné à `n` places :
    // l'arité est une plage, pas `Exact(0)` déduit de la signature sans paramètre.
    specs.push(runtime_with_behavior(
        "__kastel_sync_channel",
        function(
            &[],
            Generic {
                name: "Channel".into(),
                arguments: vec![Dynamic],
            },
        ),
        Arity::Range { min: 0, max: 1 },
        NativeCallBehavior::ChannelConstructor,
    ));
    specs.push(runtime("__kastel_sync_mutex", function(&[], Named("Mutex".into()))));
    specs.push(runtime(
        "__kastel_sync_semaphore",
        function(&[Int], Named("Semaphore".into())),
    ));
    specs.push(runtime(
        "__kastel_sync_wait_group",
        function(&[], Named("WaitGroup".into())),
    ));
    specs.push(runtime(
        "__kastel_sync_barrier",
        function(&[Int], Named("Barrier".into())),
    ));
    specs.push(runtime("__kastel_sync_rwlock", function(&[], Named("RwLock".into()))));
    specs.push(runtime("__kastel_sync_event", function(&[], Named("Event".into()))));
    specs.push(runtime(
        "__kastel_sync_condvar",
        function(&[Named("Mutex".into())], Named("Condvar".into())),
    ));
    specs.push(intrinsic(Intrinsic::Yield, function(&[], None)));
    specs.push(intrinsic(Intrinsic::Sleep, function(&[Int], None)));
    specs.push(intrinsic_with_arity(
        Intrinsic::Select,
        Dynamic,
        Arity::Range { min: 1, max: 2 },
    ));

    // Option / Result.
    specs.push(runtime(
        "Some",
        generic_function(
            &[Type::TypeParam("T".into())],
            Generic {
                name: "Option".into(),
                arguments: vec![Type::TypeParam("T".into())],
            },
            &["T"],
        ),
    ));
    specs.push(runtime(
        "Ok",
        generic_function(
            &[Type::TypeParam("T".into())],
            Generic {
                name: "Result".into(),
                arguments: vec![Type::TypeParam("T".into()), Dynamic],
            },
            &["T"],
        ),
    ));
    specs.push(runtime(
        "Err",
        generic_function(
            &[Type::TypeParam("E".into())],
            Generic {
                name: "Result".into(),
                arguments: vec![Dynamic, Type::TypeParam("E".into())],
            },
            &["E"],
        ),
    ));

    // Conversion / système.
    specs.push(runtime("int", unary(Dynamic, Int)));
    specs.push(runtime("float", unary(Dynamic, Float)));
    specs.push(runtime("str", unary(Dynamic, Str)));
    specs.push(runtime("bool", unary(Dynamic, Bool)));
    specs.push(runtime("type", unary(Dynamic, Str)));
    specs.push(runtime("clock", function(&[], Float)));
    specs.push(runtime("cwd", function(&[], Str)));
    specs.push(runtime("env", unary(Str, Dynamic)));

    // Math natives. Le runtime accepte int ou float via `expect_number` pour
    // les opérations numériques génériques ; les fonctions trigonométriques
    // renvoient toujours Float.
    specs.push(runtime("abs", unary(Dynamic, Dynamic)));
    specs.push(runtime("floor", unary(Dynamic, Int)));
    specs.push(runtime("ceil", unary(Dynamic, Int)));
    specs.push(runtime("round", unary(Dynamic, Int)));
    specs.push(runtime("sqrt", unary(Float, Float)));
    specs.push(runtime("pow", binary(Dynamic, Dynamic, Dynamic)));
    specs.push(runtime("min", binary(Dynamic, Dynamic, Dynamic)));
    specs.push(runtime("max", binary(Dynamic, Dynamic, Dynamic)));

    for name in [
        "sin", "cos", "tan", "asin", "acos", "atan", "exp", "log", "log10",
    ] {
        specs.push(runtime(name, unary(Float, Float)));
    }

    specs.push(runtime("atan2", binary(Float, Float, Float)));
    specs.push(runtime("rand", function(&[], Float)));
    specs.push(runtime("rand_int", unary(Dynamic, Int)));
    specs.push(runtime("rand_range", binary(Dynamic, Dynamic, Int)));

    // Arithmétique cyclique explicite.
    specs.push(runtime("wrapping_add", binary(Int, Int, Int)));
    specs.push(runtime("wrapping_sub", binary(Int, Int, Int)));
    specs.push(runtime("wrapping_mul", binary(Int, Int, Int)));

    // Division entière exacte, arrondie vers -infini.
    specs.push(runtime("idiv", binary(Dynamic, Dynamic, Int)));

    // Structures / utilitaires.
    specs.push(runtime(
        "dict",
        function(&[], Dict(Box::new(Dynamic), Box::new(Dynamic))),
    ));
    // `range` accepte 1, 2 ou 3 arguments. Son type d'élément reste dynamique
    // ici, mais sa cardinalité est entièrement connue statiquement.
    specs.push(runtime_with_behavior(
        "range",
        Dynamic,
        Arity::Range { min: 1, max: 3 },
        NativeCallBehavior::RangeConstructor,
    ));
    specs.push(runtime("list", unary(Dynamic, ListDynamic)));

    // Debug.
    specs.push(runtime("inspect", unary(Dynamic, Str)));
    specs.push(runtime("debug", unary(Dynamic, Dynamic)));
    specs.push(runtime_with_arity("format", Dynamic, Arity::AtLeast(1)));

    // JSON.
    specs.push(runtime("json_encode", unary(Dynamic, Str)));
    specs.push(runtime("json_decode", unary(Str, Dynamic)));

    // Regular expressions. `RegexMatch` reste une structurelle du point de
    // vue du compilateur : le module `std.regex` lui donne le nom officiel.
    let regex_match = Record(vec![
        ("start".into(), Int),
        ("end".into(), Int),
        ("text".into(), Str),
        (
            "groups".into(),
            List(Box::new(Generic {
                name: "Option".into(),
                arguments: vec![Str],
            })),
        ),
    ]);
    specs.push(runtime(
        "regex_is_match",
        binary(
            Str,
            Str,
            Generic {
                name: "Result".into(),
                arguments: vec![Bool, Str],
            },
        ),
    ));
    specs.push(runtime(
        "regex_find",
        function(
            &[Str, Str],
            Generic {
                name: "Result".into(),
                arguments: vec![
                    Generic {
                        name: "Option".into(),
                        arguments: vec![regex_match.clone()],
                    },
                    Str,
                ],
            },
        ),
    ));
    specs.push(runtime(
        "regex_find_all",
        function(
            &[Str, Str],
            Generic {
                name: "Result".into(),
                arguments: vec![List(Box::new(regex_match.clone())), Str],
            },
        ),
    ));
    specs.push(runtime(
        "regex_replace",
        function(
            &[Str, Str, Str],
            Generic {
                name: "Result".into(),
                arguments: vec![Str, Str],
            },
        ),
    ));
    specs.push(runtime(
        "regex_split",
        function(
            &[Str, Str],
            Generic {
                name: "Result".into(),
                arguments: vec![List(Box::new(Str)), Str],
            },
        ),
    ));
    specs.push(runtime("regex_escape", unary(Str, Str)));

    // HTTP/1.1 client. `headers` est un Dict<str,str> et `body` accepte
    // `None`, `str`, `List<int>` ou `Tuple<int>` au runtime.
    let http_response = Record(vec![
        ("status".into(), Int),
        ("headers".into(), Dict(Box::new(Str), Box::new(Str))),
        ("body".into(), List(Box::new(Int))),
        ("version".into(), Str),
        ("reason".into(), Str),
    ]);
    specs.push(runtime("http_get", unary(Str, http_response.clone())));
    specs.push(runtime(
        "http_request",
        function(
            &[Str, Str, Dict(Box::new(Str), Box::new(Str)), Dynamic],
            http_response,
        ),
    ));

    // Fichiers.
    specs.push(runtime("file_read", unary(Str, Str)));
    specs.push(runtime("file_read_lines", unary(Str, List(Box::new(Str)))));
    specs.push(runtime("file_read_bytes", unary(Str, List(Box::new(Int)))));
    specs.push(runtime("file_write", function(&[Str, Str], None)));
    specs.push(runtime(
        "file_write_bytes",
        function(&[Str, List(Box::new(Int))], None),
    ));
    specs.push(runtime("file_append", function(&[Str, Str], None)));
    specs.push(runtime("file_exists", unary(Str, Bool)));
    specs.push(runtime("file_delete", unary(Str, None)));
    specs.push(runtime("file_size", unary(Str, Int)));
    specs.push(runtime("file_copy", function(&[Str, Str], None)));
    specs.push(runtime("file_rename", function(&[Str, Str], None)));
    specs.push(runtime("file_canonicalize", unary(Str, Str)));
    specs.push(runtime(
        "file_metadata",
        unary(
            Str,
            Record(vec![
                ("size".into(), Int),
                ("is_file".into(), Bool),
                ("is_dir".into(), Bool),
                ("is_symlink".into(), Bool),
                ("readonly".into(), Bool),
            ]),
        ),
    ));
    specs.push(runtime("file_create_dir", unary(Str, None)));
    specs.push(runtime("file_create_dir_all", unary(Str, None)));
    specs.push(runtime("file_remove_dir", unary(Str, None)));
    specs.push(runtime("file_remove_dir_all", unary(Str, None)));
    specs.push(runtime("file_read_dir", unary(Str, List(Box::new(Str)))));

    // Handles persistants et flux tamponnés pour std.io.
    specs.push(runtime("io_file_open", unary(Str, Named("File".into()))));
    specs.push(runtime("io_file_create", unary(Str, Named("File".into()))));
    specs.push(runtime(
        "io_open_options",
        function(&[], Named("OpenOptions".into())),
    ));
    specs.push(runtime(
        "io_buf_reader",
        unary(Str, Named("BufReader".into())),
    ));
    specs.push(runtime(
        "io_buf_reader_with_capacity",
        function(&[Str, Int], Named("BufReader".into())),
    ));
    specs.push(runtime(
        "io_buf_writer",
        unary(Str, Named("BufWriter".into())),
    ));
    specs.push(runtime(
        "io_buf_writer_with_capacity",
        function(&[Str, Int], Named("BufWriter".into())),
    ));
    specs.push(runtime(
        "io_buf_writer_append",
        unary(Str, Named("BufWriter".into())),
    ));
    specs.push(runtime(
        "io_buf_writer_append_with_capacity",
        function(&[Str, Int], Named("BufWriter".into())),
    ));

    // Path.
    specs.push(runtime("path_join", unary(Dynamic, Str)));
    specs.push(runtime("path_exists", unary(Str, Bool)));
    specs.push(runtime("path_is_dir", unary(Str, Bool)));
    specs.push(runtime("path_is_file", unary(Str, Bool)));
    specs.push(runtime("path_is_absolute", unary(Str, Bool)));
    specs.push(runtime("path_is_relative", unary(Str, Bool)));
    specs.push(runtime("path_has_root", unary(Str, Bool)));
    specs.push(runtime("path_starts_with", function(&[Str, Str], Bool)));
    specs.push(runtime("path_ends_with", function(&[Str, Str], Bool)));
    specs.push(runtime("path_absolute", unary(Str, Str)));
    specs.push(runtime("path_basename", unary(Str, Str)));
    specs.push(runtime("path_dirname", unary(Str, Str)));
    specs.push(runtime("path_extension", unary(Str, Str)));
    specs.push(runtime("path_stem", unary(Str, Str)));
    specs.push(runtime("path_strip_prefix", function(&[Str, Str], Str)));
    specs.push(runtime("path_with_extension", function(&[Str, Str], Str)));
    specs.push(runtime("path_with_file_name", function(&[Str, Str], Str)));

    // OS.
    specs.push(runtime("os_name", function(&[], Str)));
    specs.push(runtime("os_arch", function(&[], Str)));
    specs.push(runtime("args", function(&[], List(Box::new(Str)))));
    specs.push(runtime_with_arity(
        "exit",
        Dynamic,
        Arity::Range { min: 0, max: 1 },
    ));

    // Réseau. Les ressources sont des types runtime spécialisés et leurs
    // méthodes sont résolues par `Type` comme pour `Channel`/`Mutex`. Les
    // sockets de lecture sont non bloquants : `None` signifie qu'aucune donnée
    // n'est disponible immédiatement.
    specs.push(runtime("ip_parse", unary(Str, Named("IpAddr".into()))));
    specs.push(runtime(
        "ipv4",
        function(&[Int, Int, Int, Int], Named("Ipv4Addr".into())),
    ));
    specs.push(runtime(
        "ipv4_from_bits",
        unary(Int, Named("Ipv4Addr".into())),
    ));
    specs.push(runtime(
        "ipv4_localhost",
        function(&[], Named("Ipv4Addr".into())),
    ));
    specs.push(runtime(
        "ipv4_unspecified",
        function(&[], Named("Ipv4Addr".into())),
    ));
    specs.push(runtime(
        "ipv4_broadcast",
        function(&[], Named("Ipv4Addr".into())),
    ));
    specs.push(runtime(
        "ipv6_localhost",
        function(&[], Named("Ipv6Addr".into())),
    ));
    specs.push(runtime(
        "ipv6_unspecified",
        function(&[], Named("Ipv6Addr".into())),
    ));
    specs.push(runtime(
        "ipv6",
        function(
            &[Int, Int, Int, Int, Int, Int, Int, Int],
            Named("Ipv6Addr".into()),
        ),
    ));
    specs.push(runtime(
        "socket_addr",
        function(&[Named("IpAddr".into()), Int], Named("SocketAddr".into())),
    ));
    specs.push(runtime(
        "socket_addr_parse",
        unary(Str, Named("SocketAddr".into())),
    ));
    specs.push(runtime(
        "socket_addr_v4",
        function(
            &[Named("Ipv4Addr".into()), Int],
            Named("SocketAddrV4".into()),
        ),
    ));
    specs.push(runtime(
        "socket_addr_v6",
        function(
            &[Named("Ipv6Addr".into()), Int, Int, Int],
            Named("SocketAddrV6".into()),
        ),
    ));
    specs.push(runtime(
        "resolve",
        function(&[Str, Int], List(Box::new(Named("SocketAddr".into())))),
    ));
    specs.push(runtime(
        "resolve_addr",
        unary(Str, List(Box::new(Named("SocketAddr".into())))),
    ));
    specs.push(runtime(
        "tcp_connect",
        function(&[Str, Int], Named("TcpStream".into())),
    ));
    specs.push(runtime(
        "tcp_connect_addr",
        unary(Named("SocketAddr".into()), Named("TcpStream".into())),
    ));
    specs.push(runtime(
        "tcp_connect_timeout",
        function(
            &[Named("SocketAddr".into()), Int],
            Named("TcpStream".into()),
        ),
    ));
    specs.push(runtime(
        "tcp_listen",
        function(&[Str, Int], Named("TcpListener".into())),
    ));
    specs.push(runtime(
        "tcp_listen_addr",
        unary(Named("SocketAddr".into()), Named("TcpListener".into())),
    ));
    specs.push(runtime(
        "udp_bind",
        function(&[Str, Int], Named("UdpSocket".into())),
    ));
    specs.push(runtime(
        "udp_bind_addr",
        unary(Named("SocketAddr".into()), Named("UdpSocket".into())),
    ));

    // Processus externes. Le second argument accepte List<str> ou Tuple<str>
    // au runtime ; Dynamic représente correctement cette surface polymorphe
    // tant que Kastel ne possède pas de type séquence commun.
    specs.push(runtime_with_behavior(
        "process_run",
        function(
            &[Str, Dynamic],
            Record(vec![
                ("stdout".into(), Str),
                ("stderr".into(), Str),
                ("code".into(), Int),
                ("success".into(), Bool),
            ]),
        ),
        Arity::Range { min: 2, max: 3 },
        NativeCallBehavior::ProcessRun,
    ));

    specs
}

/// Contrats sous la forme historique attendue par le TypeChecker.
static NATIVE_REGISTRY: OnceLock<Vec<NativeSpec>> = OnceLock::new();

fn registry() -> &'static [NativeSpec] {
    NATIVE_REGISTRY.get_or_init(build_specs).as_slice()
}

pub fn all() -> HashMap<String, Type> {
    registry()
        .iter()
        .map(|spec| (spec.name.to_string(), spec.ty.clone()))
        .collect()
}

/// Contrats visibles depuis le code utilisateur. Les symboles préfixés par
/// `__kastel_` sont des points d'entrée privés réservés à la bibliothèque standard.
pub fn public_all() -> HashMap<String, Type> {
    registry()
        .iter()
        .filter(|spec| !spec.name.starts_with("__kastel_"))
        .map(|spec| (spec.name.to_string(), spec.ty.clone()))
        .collect()
}

/// Retourne le contrat natif complet correspondant au nom donné.
pub fn spec(name: &str) -> Option<&'static NativeSpec> {
    registry().iter().find(|spec| spec.name == name)
}

/// Retourne une vue possédant les contrats natifs/intrinsèques.
///
/// Cette API conserve la compatibilité avec les tests et modules qui ont
/// besoin d'itérer sur l'ensemble de la registry sans exposer directement
/// son stockage interne.
#[allow(dead_code)]
pub fn specs() -> Vec<NativeSpec> {
    registry().to_vec()
}

/// Noms des fonctions effectivement enregistrées dans `Compiler` comme
/// globals natifs. Les intrinsèques du VM sont volontairement exclus.
pub fn compiler_native_names() -> impl Iterator<Item = &'static str> {
    registry()
        .iter()
        .filter(|spec| matches!(spec.kind, NativeKind::Runtime))
        .map(|spec| spec.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_math_signatures() {
        let types = all();

        assert_eq!(
            types.get("sin"),
            Some(&Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::Float],
                return_type: Box::new(Type::Float),
            }))
        );

        assert_eq!(
            types.get("floor"),
            Some(&Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::Dynamic],
                return_type: Box::new(Type::Int),
            }))
        );
    }

    #[test]
    fn all_native_contracts_have_unique_names_and_match_all() {
        let specs = registry();
        let all_types = all();
        let mut names = std::collections::HashSet::new();

        for spec in specs {
            assert!(names.insert(spec.name), "native dupliquée: {}", spec.name);
            assert_eq!(all_types.get(spec.name), Some(&spec.ty));
            let representative = spec.arity.expected_for(0);
            assert!(spec.arity.accepts(representative));
        }

        assert_eq!(names.len(), all_types.len());
    }

    #[test]
    fn intrinsic_identity_is_centralized() {
        for intrinsic in Intrinsic::all() {
            assert_eq!(
                spec(intrinsic.symbol()).map(|native| native.kind),
                Some(NativeKind::Intrinsic(intrinsic)),
            );
        }
    }

    #[test]
    fn concurrency_primitives_are_not_public_globals() {
        let types = public_all();
        for hidden in [
            "spawn",
            "sleep",
            "select",
            "channel",
            "mutex",
            "semaphore",
            "wait_group",
            "barrier",
            "rwlock",
            "event",
            "condvar",
        ] {
            assert!(
                !types.contains_key(hidden),
                "`{hidden}` ne doit pas être une globale native"
            );
        }
        assert!(types.contains_key("yield"), "yield() reste global");
        assert!(!types.contains_key("__kastel_thread_spawn"));
        assert!(!types.contains_key("__kastel_sync_channel"));

        let internal_types = all();
        assert!(internal_types.contains_key("__kastel_thread_spawn"));
        assert!(internal_types.contains_key("__kastel_sync_channel"));
    }

    #[test]
    fn native_call_behaviors_are_centralized() {
        assert_eq!(
            spec("Set").map(|native| native.behavior),
            Some(NativeCallBehavior::SetConstructor)
        );
        assert_eq!(
            spec("__kastel_sync_channel").map(|native| native.behavior),
            Some(NativeCallBehavior::ChannelConstructor)
        );
        assert_eq!(
            spec("range").map(|native| native.behavior),
            Some(NativeCallBehavior::RangeConstructor)
        );
        assert_eq!(
            spec("println").map(|native| native.behavior),
            Some(NativeCallBehavior::Standard)
        );
    }

    #[test]
    fn variable_native_arities_are_explicit() {
        let arity = |name: &str| spec(name).map(|native| native.arity);

        assert_eq!(arity("range"), Some(Arity::Range { min: 1, max: 3 }));
        assert_eq!(arity("input"), Some(Arity::Range { min: 0, max: 1 }));
        assert_eq!(arity("exit"), Some(Arity::Range { min: 0, max: 1 }));
        assert_eq!(arity("print"), Some(Arity::AtLeast(1)));
        assert_eq!(arity("println"), Some(Arity::AtLeast(1)));
        assert_eq!(arity("format"), Some(Arity::AtLeast(1)));
        assert_eq!(arity("Set"), Some(Arity::AtLeast(0)));
        assert_eq!(arity(Intrinsic::Spawn.symbol()), Some(Arity::AtLeast(1)));
        assert_eq!(
            arity(Intrinsic::Select.symbol()),
            Some(Arity::Range { min: 1, max: 2 })
        );
        assert_eq!(
            arity("__kastel_sync_channel"),
            Some(Arity::Range { min: 0, max: 1 })
        );
        assert_eq!(arity("process_run"), Some(Arity::Range { min: 2, max: 3 }));

        assert!(!Arity::Range { min: 1, max: 3 }.accepts(0));
        assert!(Arity::Range { min: 1, max: 3 }.accepts(2));
        assert!(!Arity::Range { min: 1, max: 3 }.accepts(4));
    }

    #[test]
    fn every_runtime_native_has_one_contract() {
        let specs = registry();
        let mut names = std::collections::HashSet::new();

        for spec in specs
            .iter()
            .filter(|spec| matches!(spec.kind, NativeKind::Runtime))
        {
            assert!(names.insert(spec.name), "native dupliquée: {}", spec.name);
        }

        assert_eq!(names.len(), 135);
        assert!(names.contains("process_run"));
        assert!(names.contains("http_get"));
        assert!(names.contains("http_request"));
        assert!(names.contains("regex_is_match"));
        assert!(names.contains("regex_find"));
        assert!(names.contains("regex_find_all"));
        assert!(names.contains("regex_replace"));
        assert!(names.contains("regex_split"));
        assert!(names.contains("regex_escape"));
        assert!(!names.contains(Intrinsic::Spawn.symbol()));
        assert!(!names.contains(Intrinsic::Yield.symbol()));
        assert!(!names.contains(Intrinsic::Sleep.symbol()));
        assert!(!names.contains(Intrinsic::Select.symbol()));
    }

    #[test]
    fn io_file_and_path_contracts_match_the_runtime_surface() {
        use Type::*;

        assert_eq!(all().remove("print"), Some(Type::Dynamic));
        assert_eq!(all().remove("println"), Some(Type::Dynamic));
        assert_eq!(all().remove("input"), Some(Type::Dynamic));

        assert_eq!(
            all().remove("io_file_open"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(Named("File".into())),
            }))
        );
        assert_eq!(
            all().remove("io_file_create"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(Named("File".into())),
            }))
        );
        assert_eq!(
            all().remove("io_open_options"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![],
                return_type: Box::new(Named("OpenOptions".into())),
            }))
        );
        assert_eq!(
            all().remove("io_buf_reader"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(Named("BufReader".into())),
            }))
        );
        assert_eq!(
            all().remove("io_buf_reader_with_capacity"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str, Int],
                return_type: Box::new(Named("BufReader".into())),
            }))
        );
        assert_eq!(
            all().remove("io_buf_writer"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(Named("BufWriter".into())),
            }))
        );
        assert_eq!(
            all().remove("io_buf_writer_with_capacity"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str, Int],
                return_type: Box::new(Named("BufWriter".into())),
            }))
        );
        assert_eq!(
            all().remove("io_buf_writer_append"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(Named("BufWriter".into())),
            }))
        );
        assert_eq!(
            all().remove("io_buf_writer_append_with_capacity"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str, Int],
                return_type: Box::new(Named("BufWriter".into())),
            }))
        );

        assert_eq!(
            all().remove("file_read"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(Str),
            }))
        );
        assert_eq!(
            all().remove("file_read_lines"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(List(Box::new(Str))),
            }))
        );
        assert_eq!(
            all().remove("file_read_bytes"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(List(Box::new(Int))),
            }))
        );
        assert_eq!(
            all().remove("file_write"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str, Str],
                return_type: Box::new(None),
            }))
        );
        assert_eq!(
            all().remove("file_write_bytes"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str, List(Box::new(Int))],
                return_type: Box::new(None),
            }))
        );
        assert_eq!(
            all().remove("file_append"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str, Str],
                return_type: Box::new(None),
            }))
        );
        assert_eq!(
            all().remove("file_exists"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(Bool),
            }))
        );
        assert_eq!(
            all().remove("file_delete"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(None),
            }))
        );
        assert_eq!(
            all().remove("file_size"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str],
                return_type: Box::new(Int),
            }))
        );

        assert_eq!(
            all().remove("path_join"),
            Some(Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Dynamic],
                return_type: Box::new(Str),
            }))
        );
        for name in [
            "path_exists",
            "path_is_dir",
            "path_is_file",
            "path_is_absolute",
            "path_is_relative",
            "path_has_root",
        ] {
            assert_eq!(
                all().remove(name),
                Some(Function(FunctionType {
                    generic_params: vec![],
                    is_async: false,
                    generic_constraints: vec![],
                    params: vec![Str],
                    return_type: Box::new(Bool),
                }))
            );
        }
        for name in [
            "path_absolute",
            "path_basename",
            "path_dirname",
            "path_extension",
            "path_stem",
        ] {
            assert_eq!(
                all().remove(name),
                Some(Function(FunctionType {
                    generic_params: vec![],
                    is_async: false,
                    generic_constraints: vec![],
                    params: vec![Str],
                    return_type: Box::new(Str),
                }))
            );
        }

        for name in ["path_starts_with", "path_ends_with"] {
            assert_eq!(
                all().remove(name),
                Some(Function(FunctionType {
                    generic_params: vec![],
                    is_async: false,
                    generic_constraints: vec![],
                    params: vec![Str, Str],
                    return_type: Box::new(Bool),
                }))
            );
        }

        for name in [
            "path_strip_prefix",
            "path_with_extension",
            "path_with_file_name",
        ] {
            assert_eq!(
                all().remove(name),
                Some(Function(FunctionType {
                    generic_params: vec![],
                    is_async: false,
                    generic_constraints: vec![],
                    params: vec![Str, Str],
                    return_type: Box::new(Str),
                }))
            );
        }
    }

    #[test]
    fn regex_native_signatures_match_runtime_surface() {
        use Type::*;
        let regex_match = Record(vec![
            ("start".into(), Int),
            ("end".into(), Int),
            ("text".into(), Str),
            (
                "groups".into(),
                List(Box::new(Generic {
                    name: "Option".into(),
                    arguments: vec![Str],
                })),
            ),
        ]);
        let find = all().remove("regex_find").expect("regex_find doit exister");
        assert_eq!(
            find,
            Function(FunctionType {
                generic_params: vec![],
                is_async: false,
                generic_constraints: vec![],
                params: vec![Str, Str],
                return_type: Box::new(Generic {
                    name: "Result".into(),
                    arguments: vec![
                        Generic {
                            name: "Option".into(),
                            arguments: vec![regex_match]
                        },
                        Str,
                    ],
                }),
            })
        );
    }

    #[test]
    fn process_run_has_a_structural_record_result() {
        let ty = all()
            .remove("process_run")
            .expect("process_run doit exister");

        assert_eq!(
            ty,
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::Str, Type::Dynamic],
                return_type: Box::new(Type::Record(vec![
                    ("stdout".into(), Type::Str),
                    ("stderr".into(), Type::Str),
                    ("code".into(), Type::Int),
                    ("success".into(), Type::Bool),
                ])),
            })
        );
    }
}
