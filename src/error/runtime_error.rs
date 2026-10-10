use crate::runtime::value::{NumericOp, Value};

// ================================================================
// RUNTIME_ERROR
// ================================================================

#[derive(Debug, Clone)]
pub enum RuntimeError {
    TypeError,
    DivisionByZero,

    WrongArgumentCount {
        expected: usize,
        found: usize,
    },

    NotCallable,
    InvalidFunction,
    NativeError,

    OptionUnwrap {
        message: Option<String>,
    },

    ResultUnwrap {
        message: Option<String>,
        expected: &'static str,
    },

    /// L'opérateur `?` n'a reçu ni `Option` ni `Result`.
    TryOperandType {
        found: String,
    },

    IndexOutOfBounds,

    ArrayIndexNotInteger,

    ArrayIndexOutOfBounds {
        index: usize,
        length: usize,
    },

    NotIndexable,
    NotObject,

    /// Tentative de mutation d'une valeur immuable (ex. `tuple[0] = x`).
    /// Porte le nom du type concerné pour le message d'erreur.
    ImmutableValue(&'static str),

    ModuleError(String),

    /// Erreur réseau native enrichie avec l'opération et la catégorie OS.
    NetworkError {
        operation: &'static str,
        kind: &'static str,
        message: String,
    },

    /// Erreur dans un spécificateur de format de chaîne (`{:.2f}`, `{:#x}`, etc.).
    FormatError(String),

    /// Une opération a atteint une limite explicite de ressources.
    ResourceLimitExceeded {
        resource: &'static str,
        limit: usize,
    },

    /// Une réservation mémoire récupérable a échoué.
    AllocationFailed {
        operation: &'static str,
    },

    ObjectFieldNotFound {
        name: String,
        suggestion: Option<String>,
    },

    NotIterable,
    IteratorExhausted,
    InvalidShiftAmount,

    /// Erreur de type enrichie pour une opération arithmétique binaire
    /// (`+ - * / %`) entre deux types incompatibles — porte l'opération et
    /// les deux types réellement rencontrés, pour un diagnostic
    /// expected/found précis. `TypeError` (générique) reste utilisé pour
    /// tous les autres cas (accès, appels, itération...) afin de ne pas
    /// avoir à faire remonter cette information partout dans la VM.
    NumericTypeError {
        operation: NumericOp,
        expected: &'static str,
        found: &'static str,
    },

    WithLocation {
        line: usize,
        column: usize,
        source: Box<RuntimeError>,
    },

    StackUnderflow,
    InvalidOpcode(u8),

    // ============================================================
    // EXCEPTION KASTEL
    // ============================================================

    /*
     * Exception explicitement lancée par :
     *
     *     throw value;
     *
     * La valeur peut être n'importe quelle Value Kastel :
     *
     *     throw "boom";
     *     throw 42;
     *     throw [1, 2, 3];
     *     throw { message: "boom" };
     */
    Thrown(Value),

    InterfaceMethodMissing {
        interface: String,
        method: String,
    },

    InterfaceMethodArityMismatch {
        interface: String,
        method: String,
        expected: usize,
        found: usize,
    },

    DuplicateMethod {
        name: String,
        arity: usize,
    },

    AmbiguousMethod {
        name: String,
    },

    /// Accès à un membre `private` depuis l'extérieur de sa classe.
    PrivateMemberAccess {
        class_name: String,
        member: String,
    },

    /// Accès à un membre `protected` depuis l'extérieur de la hiérarchie.
    ProtectedMemberAccess {
        class_name: String,
        member: String,
    },

    /// Profondeur d'appels dépassée (récursion sans fin, ou rappels
    /// natifs imbriqués trop profondément). `limit` est la limite atteinte.
    StackOverflow {
        limit: usize,
    },

    /// Structure qui se contient elle-même (ou trop profonde) : impossible
    /// à parcourir entièrement, par exemple pour `json_encode`.
    CyclicStructure,

    TaskCaptureNotAllowed,
    TaskNotFound,
    TaskDeadlock,
    TaskCancelled,
    /// Trop de tâches imbriquées : chaque `join` bloquant depuis une tâche
    /// exécute la cible sur la pile native, dont la profondeur est bornée.
    TaskNestingTooDeep,
    ChannelClosed,
    ChannelNonPositive,
    MutexDeadlock,
    MutexNotOwner,
    SemaphoreNonPositive,
    SemaphoreNotOwner,
    WaitGroupUnderflow,
    BarrierNonPositive,
    BarrierBroken,
    RwLockDeadlock,
    RwLockNotOwner,
    CondvarDeadlock,
    CondvarNotOwner,
    WaitGroupNegativeCount,
    YieldOutsideTask,

    /// Résultat hors de l'intervalle des entiers 64 bits signés
    /// (`-9223372036854775808` à `9223372036854775807`). `operation` est
    /// l'opération fautive : « addition », « multiplication », « puissance »…
    IntegerOverflow {
        operation: &'static str,
    },
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuntimeError::TypeError => {
                write!(f, "Operand must be numbers.")
            }

            RuntimeError::DivisionByZero => {
                write!(f, "Division by zero.")
            }

            RuntimeError::WrongArgumentCount { expected, found } => {
                write!(f, "Expected {expected} arguments but found {found}.")
            }

            RuntimeError::NotCallable => {
                write!(f, "Value is not callable.")
            }

            RuntimeError::InvalidFunction => {
                write!(f, "Invalid function.")
            }

            RuntimeError::NativeError => {
                write!(f, "Native function error.")
            }

            RuntimeError::OptionUnwrap { message } => match message {
                Some(message) => write!(f, "Option unwrap failed: {message}"),
                None => write!(f, "Option unwrap failed: value is None."),
            },

            RuntimeError::ResultUnwrap { message, expected } => match message {
                Some(message) => write!(f, "Result unwrap failed: {message}"),
                None => write!(f, "Result unwrap failed: expected {expected}."),
            },

            RuntimeError::TryOperandType { found } => {
                write!(f, "Operator '?' requires Option or Result, found {found}.")
            }

            RuntimeError::ArrayIndexNotInteger => {
                write!(f, "Array index must be an integer.")
            }

            RuntimeError::ArrayIndexOutOfBounds { index, length } => {
                write!(f, "Array index {index} out of bounds for length {length}.")
            }

            RuntimeError::IndexOutOfBounds => {
                write!(f, "Array index out of bounds")
            }

            RuntimeError::TaskCaptureNotAllowed => {
                write!(
                    f,
                    "spawn() requires a closure without captured local variables."
                )
            }

            RuntimeError::TaskNotFound => {
                write!(f, "Task not found.")
            }

            RuntimeError::TaskDeadlock => {
                write!(f, "Task scheduler deadlock detected.")
            }

            RuntimeError::TaskCancelled => {
                write!(f, "Task was cancelled.")
            }

            RuntimeError::TaskNestingTooDeep => {
                write!(f, "Too many nested task joins.")
            }

            RuntimeError::ChannelClosed => {
                write!(f, "Channel is closed.")
            }

            RuntimeError::ChannelNonPositive => {
                write!(f, "Channel capacity must be greater than zero.")
            }

            RuntimeError::MutexDeadlock => {
                write!(f, "Mutex is already locked by this task.")
            }

            RuntimeError::MutexNotOwner => {
                write!(f, "Mutex can only be unlocked by its owner.")
            }

            RuntimeError::SemaphoreNonPositive => {
                write!(f, "Semaphore capacity must be greater than zero.")
            }

            RuntimeError::SemaphoreNotOwner => {
                write!(
                    f,
                    "Semaphore can only be released by a task that holds a permit."
                )
            }

            RuntimeError::WaitGroupUnderflow => {
                write!(f, "WaitGroup counter cannot become negative.")
            }

            RuntimeError::WaitGroupNegativeCount => {
                write!(f, "WaitGroup count cannot be negative.")
            }

            RuntimeError::BarrierNonPositive => {
                write!(f, "Barrier parties must be greater than zero.")
            }

            RuntimeError::BarrierBroken => {
                write!(f, "Barrier is broken.")
            }

            RuntimeError::RwLockDeadlock => {
                write!(f, "RwLock acquisition would deadlock.")
            }

            RuntimeError::RwLockNotOwner => {
                write!(f, "RwLock is not owned by this task.")
            }

            RuntimeError::CondvarDeadlock => {
                write!(
                    f,
                    "Condition variable wait would deadlock because this task is already waiting on it."
                )
            }

            RuntimeError::CondvarNotOwner => {
                write!(
                    f,
                    "Condition variable wait requires owning its associated mutex."
                )
            }

            RuntimeError::YieldOutsideTask => {
                write!(f, "yield() can only be used inside a spawned task.")
            }

            RuntimeError::ModuleError(message) => {
                write!(f, "Module error: {message}")
            }

            RuntimeError::NetworkError {
                operation,
                kind,
                message,
            } => {
                write!(f, "Network error during {operation} ({kind}): {message}")
            }

            RuntimeError::FormatError(message) => {
                write!(f, "Format error: {message}")
            }

            RuntimeError::ResourceLimitExceeded { resource, limit } => {
                write!(f, "La limite de {limit} {resource} a été atteinte.")
            }

            RuntimeError::AllocationFailed { operation } => {
                write!(f, "Mémoire insuffisante pendant {operation}.")
            }

            RuntimeError::ObjectFieldNotFound { name, suggestion } => match suggestion {
                Some(suggestion) => write!(
                    f,
                    "Champ '{name}' introuvable sur l'objet. Vouliez-vous dire '{suggestion}' ?"
                ),

                None => write!(f, "Champ '{name}' introuvable sur l'objet."),
            },

            RuntimeError::NotIterable => {
                write!(
                    f,
                    "Cette valeur n'est pas itérable (utilisable dans un 'for..in')."
                )
            }

            RuntimeError::IteratorExhausted => {
                write!(f, "Itérateur déjà épuisé.")
            }

            RuntimeError::InvalidShiftAmount => {
                write!(f, "Décalage invalide : doit être compris entre 0 et 63.")
            }

            RuntimeError::NumericTypeError {
                operation,
                expected,
                found,
            } => {
                write!(
                    f,
                    "Impossible de {} une valeur '{expected}' et une valeur '{found}' (opérateur '{}').",
                    operation.verb(),
                    operation.symbol()
                )
            }

            RuntimeError::WithLocation {
                line,
                column,
                source,
            } => {
                write!(f, "ligne {line}, colonne {column} : {source}")
            }

            RuntimeError::NotIndexable => {
                write!(f, "Value is not indexable.")
            }

            RuntimeError::NotObject => {
                write!(f, "Value is not an object.")
            }

            RuntimeError::ImmutableValue(type_name) => {
                write!(
                    f,
                    "Impossible de modifier une valeur de type '{type_name}' : elle est immuable."
                )
            }

            RuntimeError::StackUnderflow => {
                write!(f, "VM stack underflow.")
            }

            RuntimeError::InvalidOpcode(opcode) => {
                write!(f, "Invalid bytecode opcode: {opcode}.")
            }

            RuntimeError::Thrown(value) => {
                write!(f, "Uncaught exception: {value:?}")
            }

            RuntimeError::InterfaceMethodMissing { interface, method } => {
                write!(f, "Interface '{}' requires method '{}'.", interface, method)
            }

            RuntimeError::InterfaceMethodArityMismatch {
                interface,
                method,
                expected,
                found,
            } => {
                write!(
                    f,
                    "Method '{}' from interface '{}' expects {} arguments but found {}.",
                    method, interface, expected, found
                )
            }

            RuntimeError::DuplicateMethod { name, arity } => {
                write!(
                    f,
                    "La méthode '{name}' avec {arity} argument(s) est déjà déclarée dans cette classe."
                )
            }

            RuntimeError::AmbiguousMethod { name } => {
                write!(
                    f,
                    "La méthode '{name}' est surchargée et ne peut pas être utilisée sans appel explicite."
                )
            }

            RuntimeError::PrivateMemberAccess { class_name, member } => {
                write!(
                    f,
                    "Le membre '{member}' de la classe '{class_name}' est privé : accès refusé en dehors de la classe."
                )
            }

            RuntimeError::ProtectedMemberAccess { class_name, member } => {
                write!(
                    f,
                    "Le membre '{member}' de la classe '{class_name}' est protégé : accès réservé à la classe qui déclare le membre."
                )
            }

            RuntimeError::StackOverflow { limit } => {
                write!(
                    f,
                    "Dépassement de la pile d'appels (profondeur maximale : {limit}). Une récursion sans condition d'arrêt ?"
                )
            }

            RuntimeError::IntegerOverflow { operation } => {
                write!(
                    f,
                    "Dépassement d'entier lors de la {operation} : les entiers Kastel sont sur 64 bits (de {} à {}).",
                    i64::MIN,
                    i64::MAX
                )
            }

            RuntimeError::CyclicStructure => {
                write!(
                    f,
                    "Structure cyclique ou trop profonde : impossible de la parcourir entièrement."
                )
            }
        }
    }
}

impl RuntimeError {
    /// Nom stable de la famille d'erreur exposée au langage.
    /// `catch(e: Err)` filtre sur la valeur structurée produite à partir de
    /// ce nom ; le constructeur `Err(...)` de `Result` reste indépendant.
    pub fn kind_name(&self) -> &'static str {
        match self {
            RuntimeError::TypeError => "TypeError",
            RuntimeError::DivisionByZero => "DivisionByZero",
            RuntimeError::WrongArgumentCount { .. } => "WrongArgumentCount",
            RuntimeError::NotCallable => "NotCallable",
            RuntimeError::InvalidFunction => "InvalidFunction",
            RuntimeError::NativeError => "NativeError",
            RuntimeError::OptionUnwrap { .. } => "OptionUnwrap",
            RuntimeError::ResultUnwrap { .. } => "ResultUnwrap",
            RuntimeError::TryOperandType { .. } => "TryOperandType",
            RuntimeError::IndexOutOfBounds => "IndexOutOfBounds",
            RuntimeError::ArrayIndexNotInteger => "ArrayIndexNotInteger",
            RuntimeError::ArrayIndexOutOfBounds { .. } => "ArrayIndexOutOfBounds",
            RuntimeError::NotIndexable => "NotIndexable",
            RuntimeError::NotObject => "NotObject",
            RuntimeError::ImmutableValue(_) => "ImmutableValue",
            RuntimeError::ModuleError(_) => "ModuleError",
            RuntimeError::NetworkError { .. } => "NetworkError",
            RuntimeError::FormatError(_) => "FormatError",
            RuntimeError::ResourceLimitExceeded { .. } => "ResourceLimitExceeded",
            RuntimeError::AllocationFailed { .. } => "AllocationFailed",
            RuntimeError::ObjectFieldNotFound { .. } => "ObjectFieldNotFound",
            RuntimeError::NotIterable => "NotIterable",
            RuntimeError::IteratorExhausted => "IteratorExhausted",
            RuntimeError::InvalidShiftAmount => "InvalidShiftAmount",
            RuntimeError::NumericTypeError { .. } => "NumericTypeError",
            RuntimeError::WithLocation { source, .. } => source.kind_name(),
            RuntimeError::StackUnderflow => "StackUnderflow",
            RuntimeError::InvalidOpcode(_) => "InvalidOpcode",
            RuntimeError::Thrown(_) => "Thrown",
            RuntimeError::InterfaceMethodMissing { .. } => "InterfaceMethodMissing",
            RuntimeError::InterfaceMethodArityMismatch { .. } => "InterfaceMethodArityMismatch",
            RuntimeError::DuplicateMethod { .. } => "DuplicateMethod",
            RuntimeError::AmbiguousMethod { .. } => "AmbiguousMethod",
            RuntimeError::PrivateMemberAccess { .. } => "PrivateMemberAccess",
            RuntimeError::ProtectedMemberAccess { .. } => "ProtectedMemberAccess",
            RuntimeError::StackOverflow { .. } => "StackOverflow",
            RuntimeError::CyclicStructure => "CyclicStructure",
            RuntimeError::IntegerOverflow { .. } => "IntegerOverflow",
            RuntimeError::TaskCaptureNotAllowed => "TaskCaptureNotAllowed",
            RuntimeError::TaskNotFound => "TaskNotFound",
            RuntimeError::TaskDeadlock => "TaskDeadlock",
            RuntimeError::TaskCancelled => "TaskCancelled",
            RuntimeError::TaskNestingTooDeep => "TaskNestingTooDeep",
            RuntimeError::ChannelClosed => "ChannelClosed",
            RuntimeError::ChannelNonPositive => "ChannelNonPositive",
            RuntimeError::MutexDeadlock => "MutexDeadlock",
            RuntimeError::MutexNotOwner => "MutexNotOwner",
            RuntimeError::SemaphoreNonPositive => "SemaphoreNonPositive",
            RuntimeError::SemaphoreNotOwner => "SemaphoreNotOwner",
            RuntimeError::WaitGroupUnderflow => "WaitGroupUnderflow",
            RuntimeError::WaitGroupNegativeCount => "WaitGroupNegativeCount",
            RuntimeError::BarrierNonPositive => "BarrierNonPositive",
            RuntimeError::BarrierBroken => "BarrierBroken",
            RuntimeError::RwLockDeadlock => "RwLockDeadlock",
            RuntimeError::RwLockNotOwner => "RwLockNotOwner",
            RuntimeError::CondvarDeadlock => "CondvarDeadlock",
            RuntimeError::CondvarNotOwner => "CondvarNotOwner",
            RuntimeError::YieldOutsideTask => "YieldOutsideTask",
        }
    }

    /// Construit le `Diagnostic` (position + titre + éventuels
    /// expected/found/help) à afficher pour cette erreur.
    ///
    /// La position vient de la variante `WithLocation` la plus externe, si
    /// présente (c'est toujours le cas pour une erreur qui a atteint la
    /// frontière `Application::run` / REPL — voir `error/mod.rs`). Pour le
    /// reste (titre, expected/found, help), seules les variantes qui
    /// portent réellement l'information nécessaire la fournissent ; les
    /// autres se contentent d'un titre basé sur leur `Display`, ce qui
    /// reste honnête plutôt que d'inventer un expected/found fictif.
    pub fn to_diagnostic(&self) -> crate::error::diagnostic::Diagnostic {
        use crate::error::diagnostic::Diagnostic;

        if let RuntimeError::WithLocation {
            line,
            column,
            source,
        } = self
        {
            let mut diagnostic = source.to_diagnostic();

            // Même précaution que côté `CompileError::to_diagnostic` : ne
            // pas écraser la position d'une erreur qui pointe déjà vers un
            // autre fichier (module importé).
            if diagnostic.source_override.is_none() {
                diagnostic.line = *line;
                diagnostic.column = *column;
            }

            return diagnostic;
        }

        match self {
            RuntimeError::NumericTypeError {
                operation,
                expected,
                found,
            } => Diagnostic::new(
                format!("impossible de {} un(e) '{expected}' et un(e) '{found}'", operation.verb()),
                0,
                0,
            )
            .with_expected(*expected)
            .with_found(*found)
            .with_help(format!(
                "convertissez l'un des deux opérandes pour qu'ils soient du même type, \
                 par exemple avec str(...) pour obtenir une chaîne, ou int(...) / float(...) \
                 pour obtenir un nombre (opérateur '{}').",
                operation.symbol()
            )),

            RuntimeError::DivisionByZero => Diagnostic::new("division par zéro", 0, 0).with_help(
                "vérifiez que le diviseur n'est jamais nul avant l'opération \
                 (par exemple avec `if diviseur != 0 { ... }`).",
            ),

            RuntimeError::WrongArgumentCount { expected, found } => {
                Diagnostic::new("nombre d'arguments incorrect", 0, 0)
                    .with_expected(format!("{expected} argument(s)"))
                    .with_found(format!("{found} argument(s)"))
            }

            RuntimeError::ArrayIndexOutOfBounds { index, length } => {
                Diagnostic::new("index de tableau hors limites", 0, 0)
                    .with_expected(if *length == 0 {
                        "un tableau non vide".to_string()
                    } else {
                        format!("un index entre 0 et {}", *length - 1)
                    })
                    .with_found(format!("{index}"))
            }

            RuntimeError::ArrayIndexNotInteger => Diagnostic::new(
                "l'index d'un tableau doit être un entier",
                0,
                0,
            )
            .with_expected("integer"),

            RuntimeError::ObjectFieldNotFound { name, suggestion } => {
                let diagnostic = Diagnostic::new(
                    format!("le champ '{name}' n'existe pas sur cet objet"),
                    0,
                    0,
                )
                .with_len(name.len());

                match suggestion {
                    Some(suggestion) => {
                        diagnostic.with_help(format!("vouliez-vous dire '{suggestion}' ?"))
                    }
                    None => diagnostic,
                }
            }

            RuntimeError::ImmutableValue(type_name) => Diagnostic::new(
                format!("impossible de modifier une valeur de type '{type_name}' : elle est immuable"),
                0,
                0,
            )
            .with_help(format!(
                "les valeurs de type '{type_name}' ne peuvent pas être modifiées en place ; \
                 créez-en une nouvelle à la place."
            )),

            RuntimeError::NotCallable => {
                Diagnostic::new("cette valeur n'est pas appelable", 0, 0)
                    .with_expected("function")
                    .with_help("vérifiez que vous appelez bien une fonction, une closure ou une méthode.")
            }

            RuntimeError::OptionUnwrap { message } => Diagnostic::new(
                message
                    .as_deref()
                    .unwrap_or("Option.unwrap() appelé sur None"),
                0,
                0,
            ),

            RuntimeError::ResultUnwrap { message, expected } => Diagnostic::new(
                message
                    .as_deref()
                    .unwrap_or(match *expected {
                        "Ok" => "Result.unwrap() appelé sur Err",
                        "Err" => "Result.unwrap_err() appelé sur Ok",
                        _ => "Result unwrap failed",
                    }),
                0,
                0,
            ),

            RuntimeError::NotIterable => Diagnostic::new(
                "cette valeur n'est pas itérable (utilisable dans un 'for..in')",
                0,
                0,
            )
            .with_expected("array, tuple, range, dict ou iterator"),

            RuntimeError::NotIndexable => Diagnostic::new("cette valeur n'est pas indexable", 0, 0)
                .with_expected("array, tuple, string ou object"),

            RuntimeError::NotObject => {
                Diagnostic::new("cette valeur n'est pas un objet", 0, 0).with_expected("object")
            }

            RuntimeError::IteratorExhausted => {
                Diagnostic::new("cet itérateur est déjà épuisé", 0, 0).with_help(
                    "vérifiez `has_next()` avant d'appeler `next()`, ou recréez l'itérateur.",
                )
            }

            RuntimeError::InvalidShiftAmount => {
                Diagnostic::new("décalage de bits invalide", 0, 0)
                    .with_expected("un entier entre 0 et 63")
            }

            RuntimeError::ModuleError(message) => {
                Diagnostic::new(format!("erreur de module : {message}"), 0, 0)
            }

            RuntimeError::NetworkError { operation, kind, message } => Diagnostic::new(
                format!("erreur réseau pendant {operation} ({kind}) : {message}"),
                0,
                0,
            ),

            RuntimeError::Thrown(value) => {
                Diagnostic::new(format!("exception non interceptée : {value}"), 0, 0).with_help(
                    "encadrez le code qui peut lever cette exception avec `try { ... } catch (e) { ... }`.",
                )
            }

            RuntimeError::InterfaceMethodMissing { interface, method } => Diagnostic::new(
                format!("il manque la méthode '{method}' requise par l'interface '{interface}'"),
                0,
                0,
            )
            .with_help(format!("ajoutez `func {method}(...) {{ ... }}` à la classe.")),

            RuntimeError::InterfaceMethodArityMismatch {
                interface,
                method,
                expected,
                found,
            } => Diagnostic::new(
                format!(
                    "la méthode '{method}' de l'interface '{interface}' n'a pas la bonne arité"
                ),
                0,
                0,
            )
            .with_expected(format!("{expected} paramètre(s)"))
            .with_found(format!("{found} paramètre(s)")),

            RuntimeError::DuplicateMethod { name, arity } => Diagnostic::new(
                format!(
                    "la méthode '{name}' avec {arity} argument(s) est déjà déclarée dans cette classe"
                ),
                0,
                0,
            ),

            RuntimeError::AmbiguousMethod { name } => Diagnostic::new(
                format!("la méthode '{name}' est surchargée"),
                0,
                0,
            )
            .with_help(
                "appelez directement la méthode avec ses arguments afin de sélectionner la surcharge correspondante.",
            ),

            RuntimeError::IntegerOverflow { operation } => Diagnostic::new(
                format!("dépassement d'entier lors de la {operation}"),
                0,
                0,
            )
            .with_help(
                "le résultat ne tient pas sur 64 bits : utilisez des flottants (ex. `x * 1.0`) ou, pour un calcul volontairement cyclique, `wrapping_add` / `wrapping_sub` / `wrapping_mul`.",
            ),

            RuntimeError::StackOverflow { limit } => Diagnostic::new(
                format!("dépassement de la pile d'appels (limite : {limit})"),
                0,
                0,
            )
            .with_help("vérifiez la condition d'arrêt de la fonction récursive."),

            RuntimeError::PrivateMemberAccess { class_name, member } => Diagnostic::new(
                format!("le membre '{member}' de la classe '{class_name}' est privé"),
                0,
                0,
            )
            .with_help(
                "utilisez une méthode publique de la classe (par exemple un accesseur) au lieu d'accéder directement au membre.",
            ),

            RuntimeError::ProtectedMemberAccess { class_name, member } => Diagnostic::new(
                format!("le membre '{member}' de la classe '{class_name}' est protégé"),
                0,
                0,
            )
            .with_help(
                "utilisez ce membre depuis la classe qui le déclare.",
            ),

            // Variantes sans donnée exploitable pour expected/found/help :
            // on garde un titre honnête (dérivé de Display) plutôt que
            // d'inventer une information qu'on n'a pas.
            other => Diagnostic::new(other.to_string(), 0, 0),
        }
    }
}
