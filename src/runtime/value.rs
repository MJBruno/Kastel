#![allow(clippy::missing_const_for_thread_local)]

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::error::runtime_error::RuntimeError;
use crate::module::module::ModuleInstance;
use crate::runtime::function::Function;
use crate::runtime::gc_handle::Gc;
use crate::runtime::hashed::{DictEntries, SetElements};
use crate::runtime::object::Object;
use crate::stdlib::NativeFn;

// ============================================================
// GARDE DE PARCOURS DES CONTENEURS (cycles et profondeur)
// ============================================================
//
// `a.add(a)` crée un tableau qui se contient lui-même. Afficher ou encoder
// une telle structure récursivement ne finirait jamais et ferait déborder la
// pile native (arrêt brutal, non rattrapable). Les parcours récursifs
// (`Display`, `json_encode`) prennent donc une garde par conteneur : un objet
// déjà en cours de parcours, ou une profondeur excessive, sont refusés.

thread_local! {
    static CONTAINER_STACK: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Profondeur maximale d'affichage (`println`, `str`, `inspect`) ; au-delà
/// le contenu est remplacé par `...`.
pub(crate) const MAX_DISPLAY_DEPTH: usize = 100;

/// Profondeur maximale d'imbrication pour `json_encode`.
pub(crate) const MAX_JSON_DEPTH: usize = 512;

/// Réserve explicitement l'espace nécessaire à un tampon temporaire du
/// runtime. Les échecs récupérables deviennent des erreurs Kastel au lieu
/// de déclencher une allocation implicite lors d'un `collect()`.
fn try_reserve_vec<T>(
    values: &mut Vec<T>,
    additional: usize,
    operation: &str,
) -> Result<(), RuntimeError> {
    values
        .try_reserve(additional)
        .map_err(|_| RuntimeError::FormatError(format!("mémoire insuffisante pour {operation}")))
}

pub(crate) struct ContainerGuard(());

impl ContainerGuard {
    /// `None` si `handle` est DÉJÀ en cours de parcours (cycle) ou si la
    /// profondeur dépasse `max_depth`.
    pub(crate) fn enter(handle: &Gc<Object>, max_depth: usize) -> Option<ContainerGuard> {
        let id = handle.as_id();

        CONTAINER_STACK.with(|stack| {
            let mut stack = stack.borrow_mut();

            if stack.len() >= max_depth || stack.contains(&id) {
                return None;
            }

            stack.push(id);

            Some(ContainerGuard(()))
        })
    }
}

impl Drop for ContainerGuard {
    fn drop(&mut self) {
        CONTAINER_STACK.with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

#[derive(Debug, Clone, Copy)]
pub enum NumericOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
}

impl NumericOp {
    /// Verbe à l'infinitif utilisé dans les diagnostics
    /// (ex. "additionner", "diviser"...).
    pub fn verb(&self) -> &'static str {
        match self {
            NumericOp::Add => "additionner",
            NumericOp::Subtract => "soustraire",
            NumericOp::Multiply => "multiplier",
            NumericOp::Divide => "diviser",
            NumericOp::Modulo => "calculer le modulo de",
        }
    }

    /// Symbole de l'opérateur, utilisé dans les diagnostics.
    pub fn symbol(&self) -> &'static str {
        match self {
            NumericOp::Add => "+",
            NumericOp::Subtract => "-",
            NumericOp::Multiply => "*",
            NumericOp::Divide => "/",
            NumericOp::Modulo => "%",
        }
    }
}

#[allow(dead_code)]
pub enum ComparisonOp {
    Equal,
    Greater,
    Less,
    LessEqual,
    GreaterEqual,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code, unpredictable_function_pointer_comparisons)]
pub enum Value {
    Integer(i64),
    Float(f64),
    Boolean(bool),

    /// Pointeur de fonction native : `Copy`, aucune allocation, ne peut
    /// jamais former de cycle — reste un Value primitif, hors du système
    /// `Object`/`Gc` (voir object.rs pour la justification complète).
    NativeFunction(NativeFn),

    /// Intervalle numérique léger et RÉUTILISABLE, produit par range().
    /// Aucune allocation sur le tas (juste 3 f64) — c'est ce qui rend
    /// range() paresseux. Reste hors du système `Object`/`Gc` pour la
    /// même raison que NativeFunction : l'y faire entrer ajouterait une
    /// allocation à chaque appel de range(), ce qui va à l'encontre du
    /// but recherché.
    Range {
        start: f64,
        stop: f64,
        step: f64,
    },

    /// TOUT ce qui est alloué sur le tas et suivi par le collecteur de
    /// cycles passe par cette seule variante : chaînes, tableaux, objets
    /// dynamiques, fonctions, closures, itérateurs à état, modules — voir
    /// object.rs pour le détail de chaque variante d'`Object`. Le GC n'a
    /// plus qu'UN SEUL registre à parcourir (voir gc.rs), au lieu d'un
    /// par type comme avant cette refonte.
    Object(Gc<Object>),

    None,
}

#[allow(dead_code)]
impl Value {
    // ============================================================
    // CONSTRUCTEURS DE COMMODITÉ
    // ============================================================
    //
    // Évitent d'avoir à écrire `Value::Object(Gc::new(Object::String(...)))`
    // en toutes lettres à chaque site d'appel — c'est LE point de passage
    // obligé pour créer chacun de ces types, exactement comme
    // `objet::new_closure`/`new_upvalue` l'étaient déjà avant cette
    // refonte pour Closure/ObjUpvalue.

    pub fn new_string(value: String) -> Self {
        Self::new_heap_object(Object::String(value))
    }

    /// Construit un tampon d’octets immuable. Le tampon n’a pas d’enfants GC.
    pub fn new_bytes(value: Vec<u8>) -> Self {
        Self::new_heap_object(Object::Bytes(value))
    }

    pub fn new_array(elements: Vec<Value>) -> Self {
        Self::new_heap_object(Object::List(elements))
    }

    /// Construit une valeur `Option<T>` runtime. `None` reste représenté par
    /// `Value::None` dans le langage ; `Some(...)` utilise cet objet GC.
    pub fn new_option(value: Option<Value>) -> Self {
        Self::new_heap_object(Object::Option(value))
    }

    pub fn new_some(value: Value) -> Self {
        Self::new_option(Some(value))
    }

    pub fn new_ok(value: Value) -> Self {
        Self::new_heap_object(Object::Result { ok: true, value })
    }

    pub fn new_err(value: Value) -> Self {
        Self::new_heap_object(Object::Result { ok: false, value })
    }

    pub fn new_channel() -> Self {
        Self::new_heap_object(Object::Channel(Rc::new(RefCell::new(
            crate::runtime::channel::ChannelState::new(),
        ))))
    }

    pub fn new_bounded_channel(capacity: usize) -> Self {
        Self::new_heap_object(Object::Channel(Rc::new(RefCell::new(
            crate::runtime::channel::ChannelState::with_capacity(capacity),
        ))))
    }

    pub fn new_mutex() -> Self {
        Self::new_heap_object(Object::Mutex(Rc::new(RefCell::new(
            crate::runtime::mutex::MutexState::new(),
        ))))
    }

    pub fn new_wait_group() -> Self {
        Self::new_heap_object(Object::WaitGroup(Rc::new(RefCell::new(
            crate::runtime::wait_group::WaitGroupState::new(),
        ))))
    }

    pub fn new_rwlock() -> Self {
        Self::new_heap_object(Object::RwLock(Rc::new(RefCell::new(
            crate::runtime::rwlock::RwLockState::new(),
        ))))
    }

    pub fn new_event() -> Self {
        Self::new_heap_object(Object::Event(Rc::new(RefCell::new(
            crate::runtime::event::EventState::new(),
        ))))
    }

    pub fn new_condvar(mutex: Rc<RefCell<crate::runtime::mutex::MutexState>>) -> Self {
        Self::new_heap_object(Object::Condvar(Rc::new(RefCell::new(
            crate::runtime::condvar::CondvarState::new(mutex),
        ))))
    }

    pub fn new_network(network: crate::runtime::net::NetworkState) -> Self {
        Self::new_heap_object(Object::Network(Rc::new(RefCell::new(network))))
    }

    pub fn new_file(file: crate::runtime::file::FileState) -> Self {
        Self::new_heap_object(Object::File(Rc::new(RefCell::new(file))))
    }

    pub fn new_open_options(options: crate::runtime::file::OpenOptionsState) -> Self {
        Self::new_heap_object(Object::OpenOptions(Rc::new(RefCell::new(options))))
    }

    pub fn new_buf_reader(reader: crate::runtime::buffered_io::BufReaderState) -> Self {
        Self::new_heap_object(Object::BufReader(Rc::new(RefCell::new(reader))))
    }

    pub fn new_buf_writer(writer: crate::runtime::buffered_io::BufWriterState) -> Self {
        Self::new_heap_object(Object::BufWriter(Rc::new(RefCell::new(writer))))
    }

    pub fn new_barrier(parties: usize) -> Self {
        Self::new_heap_object(Object::Barrier(Rc::new(RefCell::new(
            crate::runtime::barrier::BarrierState::new(parties),
        ))))
    }

    pub fn new_semaphore(capacity: usize) -> Self {
        Self::new_heap_object(Object::Semaphore(Rc::new(RefCell::new(
            crate::runtime::semaphore::SemaphoreState::new(capacity),
        ))))
    }

    pub fn new_error(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new_heap_object(Object::Error {
            kind: kind.into(),
            message: message.into(),
        })
    }

    pub fn new_bound_method(method: Gc<Object>, receiver: Value) -> Self {
        Self::new_heap_object(Object::BoundMethod {
            method: Some(method),
            receiver,
        })
    }
    pub fn new_class(
        name: String,
        interfaces: Vec<Gc<Object>>,
        methods: HashMap<String, Vec<Value>>,
        static_methods: HashMap<String, Vec<Value>>,
        statics: HashMap<String, Value>,
        private_members: HashSet<String>,
        protected_members: HashSet<String>,
    ) -> Self {
        Self::new_heap_object(Object::Class {
            name,
            interfaces,
            methods,
            static_methods,
            statics,
            private_members,
            protected_members,
        })
    }

    pub fn new_enum(name: String, variants: HashMap<String, Value>) -> Self {
        Self::new_heap_object(Object::Enum { name, variants })
    }

    pub fn new_enum_variant(
        enum_name: String,
        variant_name: String,
        methods: HashMap<String, Vec<Value>>,
    ) -> Self {
        Self::new_heap_object(Object::EnumVariant {
            enum_name,
            variant_name,
            methods,
        })
    }
    pub fn new_interface(
        name: String,
        bases: Vec<Gc<Object>>,
        methods: HashSet<(String, usize)>,
    ) -> Self {
        Self::new_heap_object(Object::Interface {
            name,
            bases,
            methods,
        })
    }
    pub fn new_instance(class: Gc<Object>) -> Self {
        Self::new_heap_object(Object::Instance {
            class: Some(class),
            fields: HashMap::new(),
        })
    }
    /// Extrait le `Gc<Object>` sous-jacent si cette valeur en est un.
    /// Sert de point d'entrée générique pour tout code qui a besoin de
    /// travailler avec la poignée elle-même plutôt qu'un accès typé
    /// (ex. le marquage GC, ou le dispatch générique de propriétés).
    pub fn as_object(&self) -> Option<&Gc<Object>> {
        match self {
            Value::Object(handle) => Some(handle),
            _ => None,
        }
    }

    // ============================================================
    // STRING
    // ============================================================

    /// Retourne le contenu si cette valeur est une chaîne, sinon `None`.
    /// Clone le contenu (plutôt que d'exposer directement le `Ref` du
    /// `RefCell`) pour rester simple à l'usage : les appelants (native.rs,
    /// machine.rs) veulent presque toujours soit une copie immédiate, soit
    /// juste tester le type.
    pub fn as_string_value(&self) -> Option<String> {
        match self {
            Value::Object(handle) => match &*handle.borrow() {
                Object::String(s) => Some(s.clone()),
                _ => None,
            },

            _ => None,
        }
    }

    pub fn is_string(&self) -> bool {
        matches!(self, Value::Object(handle) if matches!(&*handle.borrow(), Object::String(_)))
    }

    // ============================================================
    // ARRAY
    // ============================================================

    pub fn array_get(&self, index: usize) -> Result<Value, RuntimeError> {
        self.with_array(|array| {
            array
                .get(index)
                .cloned()
                .ok_or(RuntimeError::IndexOutOfBounds)
        })
    }

    pub fn array_set(&self, index: usize, value: Value) -> Result<(), RuntimeError> {
        self.with_array_mut(|array| {
            let slot = array.get_mut(index).ok_or(RuntimeError::IndexOutOfBounds)?;
            *slot = value;
            Ok(())
        })
    }

    pub fn array_len(&self) -> Result<usize, RuntimeError> {
        self.with_array(|array| Ok(array.len()))
    }

    /// Accès en lecture au `Vec<Value>` sous-jacent si cette valeur est
    /// bien un tableau, sinon `TypeError`. Centralise le "déballage"
    /// `Value::Object -> Object::List` commun à toutes les méthodes
    /// `array_*` ci-dessus.
    fn with_array<R>(
        &self,
        f: impl FnOnce(&Vec<Value>) -> Result<R, RuntimeError>,
    ) -> Result<R, RuntimeError> {
        match self {
            Value::Object(handle) => match &*handle.borrow() {
                Object::List(array) => f(array),
                _ => Err(RuntimeError::NotIndexable),
            },

            _ => Err(RuntimeError::NotIndexable),
        }
    }

    fn with_array_mut<R>(
        &self,
        f: impl FnOnce(&mut Vec<Value>) -> Result<R, RuntimeError>,
    ) -> Result<R, RuntimeError> {
        match self {
            Value::Object(handle) => match &mut *handle.borrow_mut() {
                Object::List(array) => f(array),
                _ => Err(RuntimeError::NotIndexable),
            },

            _ => Err(RuntimeError::NotIndexable),
        }
    }

    // ============================================================
    //                         TUPLE
    // ============================================================
    //
    // Tuple = séquence ordonnée et IMMUABLE Kastel, produite par un
    // littéral `(a, b, c)`. Partage sa représentation mémoire avec
    // Array (`Vec<Value>` alloué sur le tas, suivi par le GC via
    // `Object::Tuple`) mais n'expose volontairement aucune méthode de
    // mutation : ni `set`, ni push/pop/insert/remove/clear.
    // ============================================================

    pub fn new_tuple(elements: Vec<Value>) -> Self {
        Self::new_heap_object(Object::Tuple(elements))
    }

    pub fn tuple_get(&self, index: usize) -> Result<Value, RuntimeError> {
        self.with_tuple(|tuple| {
            tuple
                .get(index)
                .cloned()
                .ok_or(RuntimeError::ArrayIndexOutOfBounds {
                    index,
                    length: tuple.len(),
                })
        })
    }

    pub fn tuple_len(&self) -> Result<usize, RuntimeError> {
        self.with_tuple(|tuple| Ok(tuple.len()))
    }

    pub fn tuple_contains(&self, value: &Value) -> Result<bool, RuntimeError> {
        self.with_tuple(|tuple| {
            Ok(tuple
                .iter()
                .any(|element| Value::equals(element.clone(), value.clone())))
        })
    }

    fn with_tuple<R>(
        &self,
        f: impl FnOnce(&Vec<Value>) -> Result<R, RuntimeError>,
    ) -> Result<R, RuntimeError> {
        match self {
            Value::Object(handle) => match &*handle.borrow() {
                Object::Tuple(tuple) => f(tuple),
                _ => Err(RuntimeError::NotIndexable),
            },

            _ => Err(RuntimeError::NotIndexable),
        }
    }

    // ============================================================
    //                CLÉS : HACHAGE ET ÉGALITÉ
    // ============================================================
    //
    // Partagés par `Dict` (clés) et `Set` (éléments). Contrat : deux clés
    // ÉGALES (`key_equals`) ont le MÊME hachage (`key_hash`).
    //
    //   * nombres : `1` et `1.0` sont la même clé, comparés EXACTEMENT
    //     (`Integer(2^53 + 1)` n'égale pas `Float(2^53)`) ;
    //   * chaînes, Bytes et tuples : par contenu (ces valeurs sont immuables) ;
    //   * booléens, `None`, plages, fonctions natives : par valeur ;
    //   * tout autre objet (liste, dict, record, ensemble, fonction, instance) :
    //     par IDENTITÉ.
    // ============================================================

    /// `Integer(i) == Float(f)` sans passer par une conversion qui perd de la
    /// précision : le flottant doit être un entier exact, dans l'intervalle
    /// des i64, et égal à `i`.
    fn integer_equals_float(i: i64, f: f64) -> bool {
        const I64_MAX_EXCLUSIVE: f64 = 9_223_372_036_854_775_808.0;

        f.fract() == 0.0 && f >= i64::MIN as f64 && f < I64_MAX_EXCLUSIVE && (f as i64) == i
    }

    /// Égalité des clés de `Dict` et des éléments de `Set`.
    pub fn key_equals(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Integer(i), Value::Float(f)) | (Value::Float(f), Value::Integer(i)) => {
                Self::integer_equals_float(*i, *f)
            }

            (Value::Object(left), Value::Object(right)) => {
                if let (Object::Tuple(left), Object::Tuple(right)) =
                    (&*left.borrow(), &*right.borrow())
                {
                    return left.len() == right.len()
                        && left
                            .iter()
                            .zip(right.iter())
                            .all(|(left, right)| Self::key_equals(left, right));
                }

                Value::equals(a.clone(), b.clone())
            }

            _ => Value::equals(a.clone(), b.clone()),
        }
    }

    /// Nom historique de `key_equals` (unicité des éléments d'un ensemble).
    pub fn set_equals(a: &Value, b: &Value) -> bool {
        Self::key_equals(a, b)
    }

    /// Hachage cohérent avec `key_equals`.
    pub fn key_hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();

        self.hash_into(&mut hasher);

        hasher.finish()
    }

    fn hash_float_component(value: f64, state: &mut DefaultHasher) {
        // Rust considère -0.0 == 0.0 : leurs hachages doivent donc coïncider.
        let bits = if value == 0.0 {
            0.0f64.to_bits()
        } else {
            value.to_bits()
        };
        bits.hash(state);
    }

    fn hash_into(&self, state: &mut DefaultHasher) {
        const I64_MAX_EXCLUSIVE: f64 = 9_223_372_036_854_775_808.0;

        match self {
            Value::None => 0u8.hash(state),

            Value::Boolean(value) => {
                1u8.hash(state);
                value.hash(state);
            }

            Value::Integer(value) => {
                2u8.hash(state);
                value.hash(state);
            }

            Value::Float(value) => {
                // Un flottant ENTIER se hache comme l'entier égal (`1.0` et
                // `1` sont la même clé) ; `-0.0` tombe aussi dans ce cas.
                if value.fract() == 0.0 && *value >= i64::MIN as f64 && *value < I64_MAX_EXCLUSIVE {
                    2u8.hash(state);
                    (*value as i64).hash(state);
                } else {
                    3u8.hash(state);
                    value.to_bits().hash(state);
                }
            }

            Value::Range { start, stop, step } => {
                4u8.hash(state);
                Self::hash_float_component(*start, state);
                Self::hash_float_component(*stop, state);
                Self::hash_float_component(*step, state);
            }

            Value::NativeFunction(function) => {
                5u8.hash(state);
                (*function as usize).hash(state);
            }

            Value::Object(handle) => match &*handle.borrow() {
                Object::String(text) => {
                    6u8.hash(state);
                    text.hash(state);
                }

                Object::Bytes(bytes) => {
                    10u8.hash(state);
                    bytes.hash(state);
                }

                Object::Tuple(elements) => {
                    7u8.hash(state);
                    elements.len().hash(state);

                    for element in elements {
                        element.hash_into(state);
                    }
                }

                Object::Network(network) => {
                    8u8.hash(state);
                    network.borrow().hash_key(state);
                }

                // Option et Result sont comparés par valeur dans `equals` :
                // ils doivent donc aussi être hachés structurellement.
                Object::Option(value) => match value {
                    // `None` et `Option(None)` représentent la même absence
                    // dans le langage ; ils doivent partager leur hachage.
                    None => 0u8.hash(state),
                    Some(value) => {
                        11u8.hash(state);
                        value.hash_into(state);
                    }
                },

                Object::Result { ok, value } => {
                    12u8.hash(state);
                    ok.hash(state);
                    value.hash_into(state);
                }

                // Identité : le hachage ne dépend PAS du contenu (qui peut
                // changer) et n'emprunte donc pas l'objet.
                _ => {
                    9u8.hash(state);
                    handle.as_id().hash(state);
                }
            },
        }
    }

    // ============================================================
    //                          SET
    // ============================================================
    //
    // Set = ensemble Kastel : éléments UNIQUES, mutable, sans ordre
    // garanti (l'ordre d'insertion est conservé mais n'est pas un
    // contrat). Comme List et Dict, c'est un objet PARTAGÉ : `let b = a;`
    // désigne le même ensemble, `a.copy()` en fabrique un nouveau.
    //
    // Représentation : `Object::Set(SetElements)` (voir `runtime::hashed`) :
    // appartenance, ajout et recherche en O(1), retrait en O(n).
    // ============================================================

    /// Construit un ensemble en éliminant les doublons (le premier
    /// exemplaire est conservé).
    pub fn new_set(elements: Vec<Value>) -> Self {
        Self::try_new_set(elements).expect("échec d'allocation lors de la construction du Set")
    }

    /// Variante récupérable utilisée par les opérations natives du runtime.
    pub fn try_new_set(elements: Vec<Value>) -> Result<Self, RuntimeError> {
        Ok(Self::new_heap_object(Object::Set(
            SetElements::try_from_values(elements)?,
        )))
    }

    /// Construit un ensemble à partir d'éléments DÉJÀ uniques (sous-ensemble
    /// ou copie d'un ensemble existant) : évite de refaire le dédoublonnage.
    /// L'appelant garantit l'unicité.
    pub(crate) fn try_new_set_unchecked(elements: Vec<Value>) -> Result<Self, RuntimeError> {
        Ok(Self::new_heap_object(Object::Set(
            SetElements::try_from_unique(elements)?,
        )))
    }

    fn with_set<R>(
        &self,
        f: impl FnOnce(&SetElements) -> Result<R, RuntimeError>,
    ) -> Result<R, RuntimeError> {
        match self {
            Value::Object(handle) => match &*handle.borrow() {
                Object::Set(set) => f(set),
                _ => Err(RuntimeError::TypeError),
            },

            _ => Err(RuntimeError::TypeError),
        }
    }

    fn with_set_mut<R>(
        &self,
        f: impl FnOnce(&mut SetElements) -> Result<R, RuntimeError>,
    ) -> Result<R, RuntimeError> {
        match self {
            Value::Object(handle) => match &mut *handle.borrow_mut() {
                Object::Set(set) => f(set),
                _ => Err(RuntimeError::TypeError),
            },

            _ => Err(RuntimeError::TypeError),
        }
    }

    pub fn set_contains(&self, value: &Value) -> Result<bool, RuntimeError> {
        let hash = value.key_hash();

        self.with_set(|set| Ok(set.position(value, hash).is_some()))
    }

    /// Ajoute `value`. `true` si l'élément est nouveau, `false` s'il était
    /// déjà présent (l'ensemble n'est alors pas modifié).
    pub fn set_add(&self, value: Value) -> Result<bool, RuntimeError> {
        // Hachage et recherche AVANT l'emprunt en écriture : comparer ou
        // hacher sous un emprunt mutable ferait paniquer `s.add(s)`, où
        // `value` et l'ensemble sont le même objet.
        let hash = value.key_hash();

        if self.with_set(|set| Ok(set.position(&value, hash).is_some()))? {
            return Ok(false);
        }

        self.with_set_mut(|set| {
            set.try_push_new(value, hash)?;
            Ok(true)
        })
    }

    /// Retire `value`. `true` s'il était présent, `false` sinon (pas d'erreur).
    pub fn set_remove(&self, value: &Value) -> Result<bool, RuntimeError> {
        let hash = value.key_hash();

        let position = self.with_set(|set| Ok(set.position(value, hash)))?;

        match position {
            Some(index) => self.with_set_mut(|set| {
                set.remove_at(index);
                Ok(true)
            }),

            None => Ok(false),
        }
    }

    pub fn set_len(&self) -> Result<usize, RuntimeError> {
        self.with_set(|set| Ok(set.len()))
    }

    pub fn set_clear(&self) -> Result<(), RuntimeError> {
        self.with_set_mut(|set| {
            set.clear();
            Ok(())
        })
    }

    /// Copie des éléments (instantané, dans l'ordre interne).
    pub fn set_elements(&self) -> Result<Vec<Value>, RuntimeError> {
        self.with_set(|set| {
            let mut elements = Vec::new();
            try_reserve_vec(&mut elements, set.len(), "copie des éléments de Set")?;
            elements.extend(set.iter().cloned());
            Ok(elements)
        })
    }

    // ============================================================
    // FUNCTION
    // ============================================================

    /// Construit une valeur `Function` — utilisée par le compilateur pour
    /// peupler le pool de constantes (c'est CE constant qu'`OP_CLOSURE`
    /// retrouve ensuite à l'exécution pour fabriquer la closure elle-même).
    pub fn new_function(function: Rc<Function>) -> Self {
        Self::new_heap_object(Object::Function(function))
    }

    // ============================================================
    // MODULE
    // ============================================================

    pub fn new_module(module: Rc<ModuleInstance>) -> Self {
        Self::new_heap_object(Object::Module(module))
    }

    pub fn module_get(&self, name: &str) -> Result<Value, RuntimeError> {
        match self {
            Value::Object(handle) => match &*handle.borrow() {
                Object::Module(module) => module.get_export(name).cloned().ok_or_else(|| {
                    RuntimeError::ModuleError(format!(
                        "Module '{}' does not export '{}'",
                        module.name, name
                    ))
                }),

                _ => Err(RuntimeError::TypeError),
            },

            _ => Err(RuntimeError::TypeError),
        }
    }

    // ============================================================
    //                         DICT
    // ============================================================
    //
    // Dict = dictionnaire Kastel.
    //
    // Représentation :
    //     Object::Dict(Vec<(Value, Value)>)
    //
    // Les clés sont des Value.
    // L'ordre d'insertion est conservé.
    // ============================================================

    /// Construit un record (`{ name: "Bruno", age: 25 }`).
    /// Ensemble de surcharges d'une fonction globale (voir `Object::Overloads`).
    pub fn new_overloads(name: String, functions: Vec<Value>) -> Self {
        Self::new_heap_object(Object::Overloads { name, functions })
    }

    pub fn new_record(fields: Vec<(String, Value)>) -> Self {
        Self::new_heap_object(Object::Record(fields))
    }

    /// Copie des champs d'un record (nom, valeur), dans l'ordre.
    pub fn record_fields(&self) -> Result<Vec<(String, Value)>, RuntimeError> {
        match self {
            Value::Object(handle) => match &*handle.borrow() {
                Object::Record(fields) => Ok(fields.clone()),
                _ => Err(RuntimeError::TypeError),
            },

            _ => Err(RuntimeError::TypeError),
        }
    }

    // ------------------------------------------------------------
    // DICT : clés hachées (voir `key_hash` / `key_equals`)
    // ------------------------------------------------------------

    pub fn new_dict(entries: Vec<(Value, Value)>) -> Self {
        Self::try_new_dict(entries).expect("échec d'allocation lors de la construction du Dict")
    }

    /// Variante récupérable utilisée quand les données peuvent être contrôlées
    /// par un programme Kastel ou provenir d'une entrée externe.
    pub fn try_new_dict(entries: Vec<(Value, Value)>) -> Result<Self, RuntimeError> {
        Ok(Self::new_heap_object(Object::Dict(
            DictEntries::try_from_pairs(entries)?,
        )))
    }

    fn with_dict<R>(
        &self,
        f: impl FnOnce(&DictEntries) -> Result<R, RuntimeError>,
    ) -> Result<R, RuntimeError> {
        match self {
            Value::Object(handle) => match &*handle.borrow() {
                Object::Dict(entries) => f(entries),
                _ => Err(RuntimeError::TypeError),
            },

            _ => Err(RuntimeError::TypeError),
        }
    }

    fn with_dict_mut<R>(
        &self,
        f: impl FnOnce(&mut DictEntries) -> Result<R, RuntimeError>,
    ) -> Result<R, RuntimeError> {
        match self {
            Value::Object(handle) => match &mut *handle.borrow_mut() {
                Object::Dict(entries) => f(entries),
                _ => Err(RuntimeError::TypeError),
            },

            _ => Err(RuntimeError::TypeError),
        }
    }

    pub fn dict_get(&self, key: &Value) -> Result<Value, RuntimeError> {
        let hash = key.key_hash();

        self.with_dict(|entries| {
            entries
                .position(key, hash)
                .map(|position| entries[position].1.clone())
                .ok_or_else(|| RuntimeError::ObjectFieldNotFound {
                    name: key.to_string(),
                    suggestion: None,
                })
        })
    }

    pub fn dict_set(&self, key: &Value, value: Value) -> Result<(), RuntimeError> {
        // Hachage et recherche AVANT l'emprunt en écriture (voir `set_add`).
        let hash = key.key_hash();

        let position = self.with_dict(|entries| Ok(entries.position(key, hash)))?;

        self.with_dict_mut(|entries| {
            match position {
                Some(position) => entries.set_value_at(position, value),
                None => entries.try_push_new(key.clone(), value, hash)?,
            }

            Ok(())
        })
    }

    pub fn dict_contains(&self, key: &Value) -> Result<bool, RuntimeError> {
        let hash = key.key_hash();

        self.with_dict(|entries| Ok(entries.position(key, hash).is_some()))
    }

    pub fn dict_remove(&self, key: &Value) -> Result<Value, RuntimeError> {
        let hash = key.key_hash();

        let position = self
            .with_dict(|entries| Ok(entries.position(key, hash)))?
            .ok_or_else(|| RuntimeError::ObjectFieldNotFound {
                name: key.to_string(),
                suggestion: None,
            })?;

        self.with_dict_mut(|entries| Ok(entries.remove_at(position).1))
    }

    pub fn dict_len(&self) -> Result<usize, RuntimeError> {
        self.with_dict(|entries| Ok(entries.len()))
    }

    pub fn dict_keys(&self) -> Result<Value, RuntimeError> {
        self.with_dict(|entries| {
            let mut keys = Vec::new();
            try_reserve_vec(&mut keys, entries.len(), "Dict.keys()")?;
            keys.extend(entries.iter().map(|(key, _)| key.clone()));

            Ok(Value::new_array(keys))
        })
    }

    pub fn dict_values(&self) -> Result<Value, RuntimeError> {
        self.with_dict(|entries| {
            let mut values = Vec::new();
            try_reserve_vec(&mut values, entries.len(), "Dict.values()")?;
            values.extend(entries.iter().map(|(_, value)| value.clone()));

            Ok(Value::new_array(values))
        })
    }

    pub fn dict_items(&self) -> Result<Value, RuntimeError> {
        self.with_dict(|entries| {
            let mut items = Vec::new();
            try_reserve_vec(&mut items, entries.len(), "Dict.entries()")?;

            for (key, value) in entries.iter() {
                let mut pair = Vec::new();
                try_reserve_vec(&mut pair, 2, "paire Dict.entries()")?;
                pair.push(key.clone());
                pair.push(value.clone());
                items.push(Value::new_array(pair));
            }

            Ok(Value::new_array(items))
        })
    }

    pub fn dict_clear(&self) -> Result<(), RuntimeError> {
        self.with_dict_mut(|entries| {
            entries.clear();
            Ok(())
        })
    }

    // ============================================================
    //                      ACCÈS UNIFIÉ AUX PROPRIÉTÉS
    // ============================================================
    //
    // Utilisé par les opcodes GetProperty/SetProperty : `user.name` et
    // `module.export` partagent la même syntaxe (Expression::Member), donc
    // la VM n'a pas besoin de savoir à la compilation lequel des deux
    // c'est — elle demande juste "récupère/assigne la propriété `name`" et
    // laisse le type réel de la valeur décider du comportement.

    pub fn get_property(&self, name: &str) -> Result<Value, RuntimeError> {
        match self {
            Value::Object(handle) => {
                match &*handle.borrow() {
                    Object::Module(_) => self.module_get(name),

                    Object::Instance { class, fields } => {
                        if let Some(value) = fields.get(name) {
                            return Ok(value.clone());
                        }

                        let class_handle = class.clone().ok_or(RuntimeError::TypeError)?;

                        let class_object = class_handle.borrow();
                        let Object::Class { methods, .. } = &*class_object else {
                            return Err(RuntimeError::TypeError);
                        };

                        if let Some(overloads) = methods.get(name) {
                            if overloads.len() == 1 {
                                let method_handle = match &overloads[0] {
                                    Value::Object(handle) => handle.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                };

                                return Ok(Value::new_bound_method(method_handle, self.clone()));
                            }

                            return Err(RuntimeError::AmbiguousMethod {
                                name: name.to_string(),
                            });
                        }

                        Err(RuntimeError::ObjectFieldNotFound {
                            name: name.to_string(),
                            suggestion: None,
                        })
                    }

                    Object::Enum { variants, .. } => variants.get(name).cloned().ok_or_else(|| {
                        RuntimeError::ObjectFieldNotFound {
                            name: name.to_string(),
                            suggestion: None,
                        }
                    }),

                    // `NomClasse.champ` (champ statique) / `NomClasse.methode`
                    // (méthode statique, sans appel : la valeur EST la closure,
                    // il n'y a pas de receveur à lier contrairement à une
                    // méthode d'instance). Ni l'un ni l'autre n'est hérité.
                    Object::Class {
                        statics,
                        static_methods,
                        ..
                    } => {
                        if let Some(value) = statics.get(name) {
                            return Ok(value.clone());
                        }

                        if let Some(overloads) = static_methods.get(name) {
                            if overloads.len() == 1 {
                                return Ok(overloads[0].clone());
                            }

                            return Err(RuntimeError::AmbiguousMethod {
                                name: name.to_string(),
                            });
                        }

                        Err(RuntimeError::ObjectFieldNotFound {
                            name: name.to_string(),
                            suggestion: None,
                        })
                    }

                    Object::EnumVariant { methods, .. } => {
                        if let Some(overloads) = methods.get(name) {
                            if overloads.len() == 1 {
                                let method_handle = match &overloads[0] {
                                    Value::Object(handle) => handle.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                };

                                return Ok(Value::new_bound_method(method_handle, self.clone()));
                            }

                            return Err(RuntimeError::AmbiguousMethod {
                                name: name.to_string(),
                            });
                        }

                        Err(RuntimeError::ObjectFieldNotFound {
                            name: name.to_string(),
                            suggestion: None,
                        })
                    }

                    // Un dict se lit par clé (`d["name"]`, `d.get("name")`),
                    // PAS par `d.name` : les champs nommés sont ceux d'un record.
                    Object::Dict(_) => Err(RuntimeError::ObjectFieldNotFound {
                        name: name.to_string(),
                        suggestion: Some(format!("[\"{name}\"]")),
                    }),

                    Object::Record(fields) => fields
                        .iter()
                        .find(|(field, _)| field.as_str() == name)
                        .map(|(_, value)| value.clone())
                        .ok_or_else(|| RuntimeError::ObjectFieldNotFound {
                            name: name.to_string(),
                            suggestion: None,
                        }),

                    Object::Error { kind, message } => match name {
                        "kind" => Ok(Value::new_string(kind.clone())),
                        "message" => Ok(Value::new_string(message.clone())),
                        _ => Err(RuntimeError::ObjectFieldNotFound {
                            name: name.to_string(),
                            suggestion: None,
                        }),
                    },

                    // `x.length` (propriété) a été remplacé par `x.size()`.
                    Object::List(_)
                    | Object::Tuple(_)
                    | Object::Set(_)
                    | Object::String(_)
                    | Object::Bytes(_)
                        if name == "length" =>
                    {
                        Err(RuntimeError::ObjectFieldNotFound {
                            name: name.to_string(),
                            suggestion: Some("size()".to_string()),
                        })
                    }

                    _ => Err(RuntimeError::NotObject),
                }
            }

            _ => Err(RuntimeError::NotObject),
        }
    }

    pub fn set_property(&self, name: &str, value: Value) -> Result<(), RuntimeError> {
        match self {
            Value::Object(handle) => {
                let mut object = handle.borrow_mut();

                match &mut *object {
                    // `d.name = v` sur un dict : utiliser `d["name"] = v` ou
                    // `d.set("name", v)`.
                    Object::Dict(_) => Err(RuntimeError::ObjectFieldNotFound {
                        name: name.to_string(),
                        suggestion: Some(format!("[\"{name}\"]")),
                    }),

                    // Record : forme fixe — on modifie un champ EXISTANT, on
                    // n'en ajoute pas.
                    Object::Record(fields) => {
                        match fields.iter_mut().find(|(field, _)| field.as_str() == name) {
                            Some((_, existing)) => {
                                *existing = value;
                                Ok(())
                            }

                            None => Err(RuntimeError::ObjectFieldNotFound {
                                name: name.to_string(),
                                suggestion: None,
                            }),
                        }
                    }
                    Object::Enum { .. } | Object::EnumVariant { .. } => {
                        Err(RuntimeError::ObjectFieldNotFound {
                            name: name.to_string(),
                            suggestion: None,
                        })
                    }

                    Object::Instance { fields, .. } => {
                        fields.insert(name.to_string(), value);
                        Ok(())
                    }

                    // `NomClasse.champ = valeur` : champ statique, partagé
                    // par la classe (dynamique comme un champ d'instance —
                    // on peut aussi en ajouter un nouveau, non déclaré).
                    // On refuse en revanche d'écraser une méthode statique.
                    Object::Class {
                        statics,
                        static_methods,
                        ..
                    } => {
                        if static_methods.contains_key(name) {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: name.to_string(),
                                suggestion: None,
                            });
                        }

                        statics.insert(name.to_string(), value);
                        Ok(())
                    }

                    _ => Err(RuntimeError::NotObject),
                }
            }

            _ => Err(RuntimeError::NotObject),
        }
    }

    /// Construit un `Value::Object` autour de n'importe quelle variante
    /// `Object`, en l'enregistrant systématiquement auprès du GC. Unique
    /// point de passage PRIVÉ pour créer un `Gc<Object>` depuis `Value` —
    /// les constructeurs publics ci-dessus (`new_string`, `new_array`,
    /// `new_module`, `new_object`, `new_function`) passent tous par lui.
    fn new_heap_object(object: Object) -> Self {
        let handle = Gc::new(object);

        crate::runtime::gc::register_object(&handle);

        Value::Object(handle)
    }

    // ============================================================
    //                    AFFICHAGE DES CONTENEURS
    // ============================================================
    //
    // `Display` (ci-dessous) affiche une chaîne de premier niveau sans
    // guillemets (`print("hi")` -> hi), exactement comme Python's
    // `print`. Mais UNE FOIS IMBRIQUÉE dans un array/dict/tuple, une
    // chaîne doit être visuellement distinguable des autres valeurs
    // (`[1, "1"]` ne doit pas s'afficher `[1, 1]`) : c'est le rôle de
    // `fmt_repr`, utilisé pour chaque ÉLÉMENT d'un conteneur. Comme
    // `fmt_repr` retombe sur `Display` pour tout ce qui n'est pas une
    // chaîne — y compris les conteneurs imbriqués, qui repassent par
    // leurs propres arms `Array`/`Tuple`/`Dict` — la mise entre
    // guillemets se propage automatiquement à n'importe quelle
    // profondeur d'imbrication.

    fn fmt_sequence(
        f: &mut std::fmt::Formatter<'_>,
        open: &str,
        close: &str,
        elements: &[Value],
    ) -> std::fmt::Result {
        write!(f, "{open}")?;

        for (index, value) in elements.iter().enumerate() {
            if index > 0 {
                write!(f, ", ")?;
            }

            value.fmt_repr(f)?;
        }

        write!(f, "{close}")
    }

    fn fmt_repr(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Object(handle) => match &*handle.borrow() {
                Object::String(value) => {
                    write!(f, "\"{}\"", Self::escape_string_repr(value))
                }

                _ => write!(f, "{self}"),
            },

            _ => write!(f, "{self}"),
        }
    }

    fn escape_string_repr(value: &str) -> String {
        let mut escaped = String::with_capacity(value.len());

        for character in value.chars() {
            match character {
                '"' => escaped.push_str("\\\""),
                '\\' => escaped.push_str("\\\\"),
                '\n' => escaped.push_str("\\n"),
                '\t' => escaped.push_str("\\t"),
                '\r' => escaped.push_str("\\r"),
                other => escaped.push(other),
            }
        }

        escaped
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Integer(value) => {
                write!(f, "{value}")
            }

            Value::Float(value) => {
                // Toujours au moins un point décimal, même pour une valeur
                // entière (5.0, pas 5) : c'est ce qui permet de distinguer
                // visuellement un Float d'un Integer, comme repr() en
                // Python. NaN/Infinity gardent leur affichage naturel.
                if value.fract() == 0.0 && value.is_finite() {
                    write!(f, "{value:.1}")
                } else {
                    write!(f, "{value}")
                }
            }

            Value::Boolean(value) => {
                write!(f, "{value}")
            }

            Value::None => {
                write!(f, "None")
            }

            Value::NativeFunction(function) => {
                write!(f, "<nativeFn '{:?}'>", function)
            }

            Value::Range { start, stop, step } => {
                if *step == 1.0 {
                    write!(f, "range({start}, {stop})")
                } else {
                    write!(f, "range({start}, {stop}, {step})")
                }
            }

            Value::Object(handle) => {
                // Cycle (`a.add(a)`) ou imbrication excessive : on n'entre
                // pas, on écrit `...` (voir `ContainerGuard`).
                let is_container = matches!(
                    &*handle.borrow(),
                    Object::List(_)
                        | Object::Option(_)
                        | Object::Result { .. }
                        | Object::Error { .. }
                        | Object::Tuple(_)
                        | Object::Set(_)
                        | Object::Dict(_)
                        | Object::Record(_)
                );

                let _guard = if is_container {
                    match ContainerGuard::enter(handle, MAX_DISPLAY_DEPTH) {
                        Some(guard) => Some(guard),
                        None => return write!(f, "..."),
                    }
                } else {
                    None
                };

                match &*handle.borrow() {
                    Object::String(value) => write!(f, "{value}"),
                    Object::Bytes(value) => write!(f, "Bytes({value:?})"),

                    Object::List(array) => Self::fmt_sequence(f, "[", "]", array),

                    Object::Option(Some(value)) => write!(f, "Some({value})"),
                    Object::Option(None) => write!(f, "None"),
                    Object::Result { ok: true, value } => write!(f, "Ok({value})"),
                    Object::Result { ok: false, value } => write!(f, "Err({value})"),
                    Object::Error { kind, message } => write!(f, "Err<{kind}>({message})"),
                    Object::Task(task) => write!(f, "Task({})", task.id),
                    Object::Channel(channel) => {
                        write!(f, "Channel(size={})", channel.borrow().size())
                    }
                    Object::Mutex(_) => write!(f, "Mutex"),
                    Object::Semaphore(semaphore) => {
                        write!(f, "Semaphore(available={})", semaphore.borrow().available())
                    }
                    Object::WaitGroup(wait_group) => {
                        write!(f, "WaitGroup(count={})", wait_group.borrow().count())
                    }
                    Object::Barrier(barrier) => {
                        let state = barrier.borrow();
                        write!(f, "Barrier({}/{})", state.arrived(), state.parties())
                    }
                    Object::RwLock(rwlock) => {
                        let state = rwlock.borrow();
                        write!(
                            f,
                            "RwLock(readers={}, writer={})",
                            state.reader_count(),
                            state.is_write_locked()
                        )
                    }

                    Object::Event(event) => {
                        write!(f, "Event(set={})", event.borrow().is_set())
                    }
                    Object::Condvar(condvar) => {
                        write!(f, "Condvar(waiters={})", condvar.borrow().waiter_count())
                    }
                    Object::Network(network) => write!(f, "{}", network.borrow().display_name()),
                    Object::File(file) => {
                        let file = file.borrow();
                        if file.is_closed() {
                            write!(f, "File({}, closed)", file.path.display())
                        } else {
                            write!(f, "File({})", file.path.display())
                        }
                    }
                    Object::OpenOptions(options) => {
                        let options = options.borrow();
                        write!(
                            f,
                            "OpenOptions(read={}, write={}, append={}, truncate={}, create={}, create_new={})",
                            options.read,
                            options.write,
                            options.append,
                            options.truncate,
                            options.create,
                            options.create_new,
                        )
                    }
                    Object::BufReader(reader) => {
                        let reader = reader.borrow();
                        if reader.is_closed() {
                            write!(f, "BufReader({}, closed)", reader.path.display())
                        } else {
                            write!(f, "BufReader({})", reader.path.display())
                        }
                    }
                    Object::BufWriter(writer) => {
                        let writer = writer.borrow();
                        if writer.is_closed() {
                            write!(f, "BufWriter({}, closed)", writer.path.display())
                        } else {
                            write!(f, "BufWriter({})", writer.path.display())
                        }
                    }

                    // Tuple à un seul élément : virgule finale (`(1,)`) pour
                    // le distinguer visuellement d'un simple groupement
                    // `(1)`, comme la syntaxe littérale elle-même l'exige.
                    Object::Tuple(elements) if elements.len() == 1 => {
                        write!(f, "(")?;
                        elements[0].fmt_repr(f)?;
                        write!(f, ",)")
                    }

                    Object::Tuple(elements) => Self::fmt_sequence(f, "(", ")", elements),

                    // `{1, 2, 3}` ; l'ensemble vide s'écrit `Set()` car `{}` est
                    // le dict vide.
                    Object::Set(elements) if elements.is_empty() => write!(f, "Set()"),

                    Object::Set(elements) => Self::fmt_sequence(f, "{", "}", elements),

                    Object::Dict(fields) => {
                        write!(f, "{{")?;

                        for (index, (key, value)) in fields.iter().enumerate() {
                            if index > 0 {
                                write!(f, ", ")?;
                            }

                            key.fmt_repr(f)?;
                            write!(f, ": ")?;
                            value.fmt_repr(f)?;
                        }

                        write!(f, "}}")
                    }

                    // `{name: "Bruno", age: 25}` : noms de champs SANS guillemets
                    // (contrairement aux clés de dict).
                    Object::Record(fields) => {
                        write!(f, "{{")?;

                        for (index, (name, value)) in fields.iter().enumerate() {
                            if index > 0 {
                                write!(f, ", ")?;
                            }

                            write!(f, "{name}: ")?;
                            value.fmt_repr(f)?;
                        }

                        write!(f, "}}")
                    }

                    Object::Function(function) => {
                        write!(f, "<fun '{}'>", function.name)
                    }

                    Object::Overloads { name, functions } => {
                        write!(f, "<fun '{}' ({} surcharges)>", name, functions.len())
                    }

                    Object::Closure(closure) => {
                        write!(f, "<closure '{}'>", closure.function.name)
                    }

                    Object::Iterator(_) => {
                        write!(f, "<iterator>")
                    }

                    Object::Module(module) => {
                        write!(f, "<module '{}'>", module.name)
                    }
                    Object::Class { name, .. } => {
                        write!(f, "<class '{}'>", name)
                    }

                    Object::Instance { class, .. } => match class.as_ref() {
                        Some(class_handle) => {
                            let class_ref = class_handle.borrow();

                            match &*class_ref {
                                Object::Class { name, .. } => {
                                    write!(f, "<{} instance>", name)
                                }
                                _ => write!(f, "<instance>"),
                            }
                        }
                        None => write!(f, "<instance>"),
                    },
                    Object::Interface { name, .. } => {
                        write!(f, "<interface '{}'>", name)
                    }
                    Object::Enum { name, .. } => {
                        write!(f, "<enum '{}'>", name)
                    }
                    Object::EnumVariant {
                        enum_name,
                        variant_name,
                        ..
                    } => {
                        write!(f, "{enum_name}.{variant_name}")
                    }
                    Object::BoundMethod { .. } => {
                        write!(f, "<bound method>")
                    }
                }
            }
        }
    }
}

impl Value {
    // ============================================================
    // TRUTHINESS
    // ============================================================

    pub fn is_truthy(&self) -> bool {
        match self {
            Value::None => false,

            Value::Boolean(value) => *value,

            Value::Integer(value) => *value != 0,

            Value::Float(value) => *value != 0.0 && !value.is_nan(),

            Value::Object(handle) => match &*handle.borrow() {
                Object::String(value) => !value.is_empty(),
                Object::Bytes(value) => !value.is_empty(),
                _ => true,
            },

            _ => true,
        }
    }

    // ============================================================
    // TYPE NAME (pour les diagnostics d'erreur)
    // ============================================================

    /// Nom lisible du type de cette valeur, utilisé uniquement pour les
    /// messages d'erreur (expected/found). Volontairement séparé de
    /// `native_type()` (stdlib/system.rs, exposé au langage via `type()`)
    /// pour ne rien risquer côté sémantique du langage : celui-ci reste
    /// inchangé, celui-ci n'est utilisé que pour l'affichage.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Integer(_) => "integer",
            Value::Float(_) => "float",
            Value::Boolean(_) => "boolean",
            Value::None => "none",
            Value::Range { .. } => "range",
            Value::NativeFunction(_) => "function",

            Value::Object(handle) => match &*handle.borrow() {
                Object::String(_) => "string",
                Object::Bytes(_) => "Bytes",
                Object::List(_) => "list",
                Object::Option(_) => "Option",
                Object::Result { .. } => "Result",
                Object::Error { .. } => "Err",
                Object::Task(_) => "Task",
                Object::Channel(_) => "Channel",
                Object::Mutex(_) => "Mutex",
                Object::Semaphore(_) => "Semaphore",
                Object::WaitGroup(_) => "WaitGroup",
                Object::Barrier(_) => "Barrier",
                Object::RwLock(_) => "RwLock",
                Object::Event(_) => "Event",
                Object::Condvar(_) => "Condvar",
                Object::Network(network) => network.borrow().type_name(),
                Object::File(_) => "File",
                Object::OpenOptions(_) => "OpenOptions",
                Object::BufReader(_) => "BufReader",
                Object::BufWriter(_) => "BufWriter",
                Object::Tuple(_) => "tuple",
                Object::Set(_) => "set",
                Object::Dict(_) => "dict",
                Object::Record(_) => "record",
                Object::Function(_) | Object::Closure(_) | Object::Overloads { .. } => "function",
                Object::Iterator(_) => "iterator",
                Object::Module(_) => "module",
                Object::BoundMethod { .. } => "function",
                Object::Class { .. } => "class",
                Object::Interface { .. } => "interface",
                Object::Enum { .. } | Object::EnumVariant { .. } => "enum",
                Object::Instance { .. } => "object",
            },
        }
    }

    // ============================================================
    // NUMERIC OPERATIONS
    // ============================================================

    pub fn binary_numeric_op(a: Value, b: Value, op: NumericOp) -> Result<Value, RuntimeError> {
        let type_a = a.type_name();
        let type_b = b.type_name();

        match (a, b) {
            // Int op Int -> Int (sauf division, toujours "vraie division"
            // façon Python 3 : 7 / 2 == 3.5, pas 3 — Kastel n'a pas
            // d'opérateur de division entière séparé).
            (Value::Integer(a), Value::Integer(b)) => match op {
                // Les entiers sont sur 64 bits SIGNÉS et ne « bouclent » jamais :
                // un résultat hors intervalle est une erreur, pas un nombre
                // faux (`factorial(21)` renvoyait un négatif). Pour un calcul
                // volontairement cyclique : `wrapping_add/sub/mul`.
                NumericOp::Add => {
                    a.checked_add(b)
                        .map(Value::Integer)
                        .ok_or(RuntimeError::IntegerOverflow {
                            operation: "addition",
                        })
                }

                NumericOp::Subtract => {
                    a.checked_sub(b)
                        .map(Value::Integer)
                        .ok_or(RuntimeError::IntegerOverflow {
                            operation: "soustraction",
                        })
                }

                NumericOp::Multiply => {
                    a.checked_mul(b)
                        .map(Value::Integer)
                        .ok_or(RuntimeError::IntegerOverflow {
                            operation: "multiplication",
                        })
                }

                NumericOp::Divide => {
                    if b == 0 {
                        return Err(RuntimeError::DivisionByZero);
                    }

                    Ok(Value::Float(a as f64 / b as f64))
                }

                NumericOp::Modulo => {
                    if b == 0 {
                        return Err(RuntimeError::DivisionByZero);
                    }

                    if a == i64::MIN && b == -1 {
                        return Ok(Value::Integer(0));
                    }

                    Ok(Value::Integer(a % b))
                }
            },

            // Toute combinaison impliquant un Float est promue en Float.
            (Value::Integer(a), Value::Float(b)) => Self::number_op(a as f64, b, op),
            (Value::Float(a), Value::Integer(b)) => Self::number_op(a, b as f64, op),
            (Value::Float(a), Value::Float(b)) => Self::number_op(a, b, op),

            _ => Err(RuntimeError::NumericTypeError {
                operation: op,
                expected: type_a,
                found: type_b,
            }),
        }
    }

    fn number_op(a: f64, b: f64, op: NumericOp) -> Result<Value, RuntimeError> {
        match op {
            NumericOp::Add => Ok(Value::Float(a + b)),

            NumericOp::Subtract => Ok(Value::Float(a - b)),

            NumericOp::Multiply => Ok(Value::Float(a * b)),

            NumericOp::Divide => {
                if b == 0.0 {
                    return Err(RuntimeError::DivisionByZero);
                }

                Ok(Value::Float(a / b))
            }

            // Même règle que la division : un modulo par zéro est une
            // erreur, pas un NaN silencieux (`1 % 0` et `1.0 % 0.0`
            // doivent se comporter pareil).
            NumericOp::Modulo => {
                if b == 0.0 {
                    return Err(RuntimeError::DivisionByZero);
                }

                Ok(Value::Float(a % b))
            }
        }
    }

    pub fn negate_values(a: Value) -> Result<Value, RuntimeError> {
        match a {
            Value::Integer(a) => {
                a.checked_neg()
                    .map(Value::Integer)
                    .ok_or(RuntimeError::IntegerOverflow {
                        operation: "négation",
                    })
            }

            Value::Float(a) => Ok(Value::Float(-a)),

            _ => Err(RuntimeError::TypeError),
        }
    }

    // ============================================================
    // COMPARISON
    // ============================================================

    /// Ordre EXACT entre un entier et un flottant, sans conversion de
    /// l'entier en f64 (qui perd de la précision au-delà de 2^53 et rendait
    /// `==` — exact — incohérent avec `<`/`>`). `None` si `b` est NaN
    /// (non ordonné).
    pub(crate) fn compare_integer_float(a: i64, b: f64) -> Option<std::cmp::Ordering> {
        use std::cmp::Ordering;

        const I64_MAX_EXCLUSIVE: f64 = 9_223_372_036_854_775_808.0;

        if b.is_nan() {
            return None;
        }

        // Hors de l'intervalle des i64 (±infini compris) : l'ordre est évident.
        if b >= I64_MAX_EXCLUSIVE {
            return Some(Ordering::Less);
        }

        if b < -I64_MAX_EXCLUSIVE {
            return Some(Ordering::Greater);
        }

        // `b` est dans [i64::MIN, 2^63) : sa partie entière tient dans un i64.
        let truncated = b.trunc();

        match a.cmp(&(truncated as i64)) {
            Ordering::Equal => {
                let fraction = b - truncated;

                if fraction > 0.0 {
                    Some(Ordering::Less)
                } else if fraction < 0.0 {
                    Some(Ordering::Greater)
                } else {
                    Some(Ordering::Equal)
                }
            }

            other => Some(other),
        }
    }

    /// Applique `op` à un ordre éventuellement indéfini (`None` = NaN) :
    /// toute comparaison avec NaN est fausse, comme en IEEE 754.
    fn ordering_satisfies(ordering: Option<std::cmp::Ordering>, op: ComparisonOp) -> bool {
        use std::cmp::Ordering;

        match (ordering, op) {
            (None, _) => false,

            (Some(ordering), ComparisonOp::Equal) => ordering == Ordering::Equal,
            (Some(ordering), ComparisonOp::Greater) => ordering == Ordering::Greater,
            (Some(ordering), ComparisonOp::Less) => ordering == Ordering::Less,
            (Some(ordering), ComparisonOp::LessEqual) => ordering != Ordering::Greater,
            (Some(ordering), ComparisonOp::GreaterEqual) => ordering != Ordering::Less,
        }
    }

    /// Compare deux valeurs numériques, Integer et Float mélangeables
    /// (5 < 5.5 doit fonctionner). La comparaison Integer/Float est
    /// EXACTE (voir `compare_integer_float`) et cohérente avec `equals` ;
    /// toute comparaison impliquant NaN est fausse.
    pub fn compare_numeric(a: Value, b: Value, op: ComparisonOp) -> Result<Value, RuntimeError> {
        let ordering = match (a, b) {
            (Value::Integer(a), Value::Integer(b)) => Some(a.cmp(&b)),

            (Value::Integer(a), Value::Float(b)) => Self::compare_integer_float(a, b),

            (Value::Float(a), Value::Integer(b)) => {
                Self::compare_integer_float(b, a).map(std::cmp::Ordering::reverse)
            }

            (Value::Float(a), Value::Float(b)) => a.partial_cmp(&b),

            _ => return Err(RuntimeError::TypeError),
        };

        Ok(Value::Boolean(Self::ordering_satisfies(ordering, op)))
    }

    // ============================================================
    // EQUALITY
    // ============================================================

    pub fn equals(a: Value, b: Value) -> bool {
        match (a, b) {
            (Value::Integer(a), Value::Integer(b)) => a == b,
            // Comparaison EXACTE : `Integer(2^53 + 1)` n'égale pas `Float(2^53)`
            // (même règle que les clés de Dict/Set, voir `key_equals`).
            (Value::Integer(a), Value::Float(b)) => Value::integer_equals_float(a, b),
            (Value::Float(a), Value::Integer(b)) => Value::integer_equals_float(b, a),
            (Value::Float(a), Value::Float(b)) => a == b,
            (
                Value::Range {
                    start: a_start,
                    stop: a_stop,
                    step: a_step,
                },
                Value::Range {
                    start: b_start,
                    stop: b_stop,
                    step: b_step,
                },
            ) => a_start == b_start && a_stop == b_stop && a_step == b_step,

            (Value::Boolean(a), Value::Boolean(b)) => a == b,

            // Seules les chaînes sont comparées PAR VALEUR ici, comme
            // avant cette refonte (tableaux/objets/closures n'étaient déjà
            // pas comparés structurellement par `==` : ce n'est pas une
            // régression, c'est la même limite qu'avant, juste préservée).
            (Value::None, Value::Object(handle)) | (Value::Object(handle), Value::None) => {
                matches!(&*handle.borrow(), Object::Option(None))
            }

            (Value::Object(a), Value::Object(b)) => {
                let a_ref = a.borrow();
                let b_ref = b.borrow();

                match (&*a_ref, &*b_ref) {
                    (Object::String(a_str), Object::String(b_str)) => a_str == b_str,
                    (Object::Bytes(a_bytes), Object::Bytes(b_bytes)) => a_bytes == b_bytes,

                    (Object::Option(a_value), Object::Option(b_value)) => {
                        match (a_value, b_value) {
                            (None, None) => true,
                            (Some(a_value), Some(b_value)) => {
                                Value::equals(a_value.clone(), b_value.clone())
                            }
                            _ => false,
                        }
                    }

                    (
                        Object::Result {
                            ok: a_ok,
                            value: a_value,
                        },
                        Object::Result {
                            ok: b_ok,
                            value: b_value,
                        },
                    ) => a_ok == b_ok && Value::equals(a_value.clone(), b_value.clone()),

                    // Un tuple est immuable : il se compare PAR CONTENU, comme
                    // quand il sert de clé de Dict/Set (`key_equals`). Avant,
                    // `(1, 2) == (1, 2)` était faux alors que `d[(1, 2)]`
                    // retrouvait la même clé.
                    (Object::Tuple(a_items), Object::Tuple(b_items)) => {
                        Gc::<Object>::ptr_eq(&a, &b)
                            || (a_items.len() == b_items.len()
                                && a_items
                                    .iter()
                                    .zip(b_items.iter())
                                    .all(|(left, right)| Value::key_equals(left, right)))
                    }

                    (Object::Network(a_network), Object::Network(b_network)) => {
                        *a_network.borrow() == *b_network.borrow()
                    }

                    _ => Gc::<Object>::ptr_eq(&a, &b),
                }
            }

            (Value::None, Value::None) => true,

            _ => false,
        }
    }
}

#[cfg(test)]
mod collection_snapshot_allocation_tests {
    use super::*;

    #[test]
    fn dict_snapshot_methods_preserve_order_and_values() {
        let dict = Value::new_dict(vec![
            (Value::Integer(1), Value::Integer(10)),
            (Value::Integer(2), Value::Integer(20)),
        ]);

        let keys = dict.dict_keys().unwrap();
        assert_eq!(keys.array_len().unwrap(), 2);
        assert_eq!(keys.array_get(0).unwrap(), Value::Integer(1));
        assert_eq!(keys.array_get(1).unwrap(), Value::Integer(2));

        let values = dict.dict_values().unwrap();
        assert_eq!(values.array_get(0).unwrap(), Value::Integer(10));
        assert_eq!(values.array_get(1).unwrap(), Value::Integer(20));

        let entries = dict.dict_items().unwrap();
        assert_eq!(entries.array_len().unwrap(), 2);
        let first = entries.array_get(0).unwrap();
        assert_eq!(first.array_get(0).unwrap(), Value::Integer(1));
        assert_eq!(first.array_get(1).unwrap(), Value::Integer(10));
    }

    #[test]
    fn temporary_vector_reservation_rejects_capacity_overflow() {
        let mut values: Vec<Value> = Vec::new();
        let error = try_reserve_vec(&mut values, usize::MAX, "test").unwrap_err();
        assert!(format!("{error}").contains("mémoire insuffisante"));
        assert!(values.is_empty());
    }
}
