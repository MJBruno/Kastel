//! Système de types de Kastel.
//!
//! Cette couche est indépendante de la VM : elle transforme les annotations
//! syntaxiques (`TypeExpr`) en types sémantiques (`Type`) et fournit les
//! opérations communes au TypeChecker : affichage, compatibilité,
//! promotion numérique et fusion de types pour l'inférence.

use std::fmt;

use crate::frontend::ast::TypeExpr;

/// Type sémantique utilisé par le vérificateur statique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Int,
    Float,
    Str,
    Bool,
    None,
    Array(Box<Type>),
    Dict(Box<Type>, Box<Type>),
    Tuple(Vec<Type>),
    /// Type objet : `{ name: str, age: int }` (champs nommés, forme fixe).
    /// Typage STRUCTUREL : tout record qui possède au moins ces champs, avec
    /// des types compatibles, convient.
    Record(Vec<(String, Type)>),
    /// Union : `int | float`.
    Union(Vec<Type>),
    /// Fonction SURCHARGÉE par arité (`func f(a)` + `func f(a, b)`), telle
    /// qu'exportée par un module : un appel choisit la signature par arité
    /// et par type.
    Overloads(Vec<FunctionType>),
    /// `Set<T>` : ensemble d'éléments uniques de type `T`.
    Set(Box<Type>),
    /// `list`, `dict`, `tuple`, `set` non paramétrés.
    ArrayDynamic,
    DictDynamic,
    TupleDynamic,
    SetDynamic,
    Range,
    Function(FunctionType),
    Named(String),
    /// Paramètre de type d'une déclaration générique (`T`, `U`, ...).
    TypeParam(String),
    /// Type du contrat implémentant une interface.
    SelfType,
    Generic {
        name: String,
        arguments: Vec<Type>,
    },
    /// Référence statique vers un module chargé par le resolver.
    Module(String),
    /// Absence d'information statique. Ce n'est jamais une erreur en soi.
    Dynamic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenericConstraint {
    Interface(Box<Type>),
}

impl GenericConstraint {
    pub fn name(&self) -> String {
        match self {
            Self::Interface(interface) => interface.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionType {
    pub generic_params: Vec<String>,
    /// `true` pour une fonction `async`. Cette information est distincte
    /// du type de retour : une fonction synchrone peut explicitement
    /// retourner un `Task<T>`, ce qui doit rester distingué de `async func`.
    pub is_async: bool,
    /// Contraintes sémantiques des paramètres génériques.
    /// Elles peuvent représenter une capability intrinsèque ou une interface
    /// Kastel utilisateur.
    pub generic_constraints: Vec<(String, Vec<GenericConstraint>)>,
    pub params: Vec<Type>,
    pub return_type: Box<Type>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericType {
    Int,
    Float,
}

impl NumericType {
    pub fn to_type(self) -> Type {
        match self {
            NumericType::Int => Type::Int,
            NumericType::Float => Type::Float,
        }
    }
}

impl Type {
    pub fn from_annotation(annotation: Option<&TypeExpr>) -> Type {
        match annotation {
            None => Type::Dynamic,
            Some(expr) => Self::from_type_expr(expr),
        }
    }

    /// Conversion sémantique d'un type syntaxique.
    ///
    /// Les noms de types inconnus sont volontairement conservés comme
    /// `Named(...)`. Cela permet les classes définies dans d'autres modules
    /// sans forcer le TypeChecker à connaître tout le graphe des imports.
    pub fn from_type_expr(expr: &TypeExpr) -> Type {
        match expr {
            TypeExpr::Named(name) => Self::from_name(name),
            TypeExpr::Generic { name, arguments } => Self::from_generic(name, arguments),

            TypeExpr::Union(members) => {
                Self::union_of(members.iter().map(Self::from_type_expr).collect())
            }

            TypeExpr::Record(fields) => Type::Record(
                fields
                    .iter()
                    .map(|(name, field)| (name.clone(), Self::from_type_expr(field)))
                    .collect(),
            ),

            TypeExpr::Tuple(elements) => {
                Type::Tuple(elements.iter().map(Self::from_type_expr).collect())
            }

            TypeExpr::Function {
                params,
                return_type,
            } => Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: params.iter().map(Self::from_type_expr).collect(),
                return_type: Box::new(Self::from_type_expr(return_type)),
            }),
        }
    }

    /// Union normalisée : aplatie, sans doublon ; un seul membre = ce type ;
    /// un membre `Dynamic` rend toute l'union dynamique.
    pub fn union_of(types: Vec<Type>) -> Type {
        let mut members: Vec<Type> = Vec::new();

        for ty in types {
            match ty {
                Type::Dynamic => return Type::Dynamic,

                Type::Union(inner) => {
                    for member in inner {
                        if !members.contains(&member) {
                            members.push(member);
                        }
                    }
                }

                other => {
                    if !members.contains(&other) {
                        members.push(other);
                    }
                }
            }
        }

        match members.len() {
            0 => Type::Dynamic,
            1 => members.remove(0),
            _ => Type::Union(members),
        }
    }

    /// Membres d'une union ; un type non union est son propre unique membre.
    pub fn members(&self) -> Vec<Type> {
        match self {
            Type::Union(members) => members.clone(),
            other => vec![other.clone()],
        }
    }

    fn from_name(name: &str) -> Type {
        match name.to_ascii_lowercase().as_str() {
            "int" => Type::Int,
            "float" => Type::Float,
            "str" | "string" => Type::Str,
            "bool" | "boolean" => Type::Bool,
            "none" | "nil" | "null" => Type::None,
            "list" => Type::ArrayDynamic,
            "dict" => Type::DictDynamic,
            "tuple" => Type::TupleDynamic,
            "set" => Type::SetDynamic,
            "range" => Type::Range,
            "dynamic" | "any" => Type::Dynamic,
            _ => Type::Named(name.to_string()),
        }
    }

    fn from_generic(name: &str, arguments: &[TypeExpr]) -> Type {
        Self::build_generic(name, arguments.iter().map(Self::from_type_expr).collect())
    }

    /// Construit un type paramétré à partir d'arguments DÉJÀ convertis (le
    /// vérificateur résout d'abord les alias : `List<Person>`).
    pub(crate) fn build_generic(name: &str, arguments: Vec<Type>) -> Type {
        let normalized = name.to_ascii_lowercase();

        match normalized.as_str() {
            "list" if arguments.len() == 1 => Type::Array(Box::new(
                arguments.into_iter().next().expect("un argument de type"),
            )),

            "dict" | "map" if arguments.len() == 2 => {
                let mut arguments = arguments.into_iter();
                let key = arguments.next().expect("type de clé");
                let value = arguments.next().expect("type de valeur");

                Type::Dict(Box::new(key), Box::new(value))
            }

            "tuple" => Type::Tuple(arguments),

            "set" if arguments.len() == 1 => Type::Set(Box::new(
                arguments.into_iter().next().expect("un argument de type"),
            )),

            _ => Type::Generic {
                name: name.to_string(),
                arguments,
            },
        }
    }

    pub fn is_dynamic(&self) -> bool {
        matches!(self, Type::Dynamic)
    }

    pub fn numeric_kind(&self) -> Option<NumericType> {
        match self {
            Type::Int => Some(NumericType::Int),
            Type::Float => Some(NumericType::Float),
            _ => None,
        }
    }

    /// Retourne `true` si `actual` peut être affecté à `expected` sans
    /// déclencher d'erreur statique.
    pub fn is_assignable_to(
        &self,
        expected: &Type,
        parents: &impl Fn(&str) -> Vec<String>,
    ) -> bool {
        if self.is_dynamic() || expected.is_dynamic() {
            return true;
        }

        if self == expected {
            return true;
        }

        // Promotion numérique sûre : int -> float.
        if matches!((self, expected), (Type::Int, Type::Float)) {
            return true;
        }

        if matches!(
            (self, expected),
            (Type::None, Type::Generic { name, arguments })
                if name.eq_ignore_ascii_case("Option") && arguments.len() == 1
        ) {
            return true;
        }

        // Union attendue : la valeur doit convenir à AU MOINS un membre ;
        // une union fournie doit voir CHACUN de ses membres convenir.
        if let Type::Union(members) = expected {
            return match self {
                Type::Union(sources) => sources
                    .iter()
                    .all(|source| source.is_assignable_to(expected, parents)),

                _ => members
                    .iter()
                    .any(|member| self.is_assignable_to(member, parents)),
            };
        }

        if let Type::Union(sources) = self {
            return sources
                .iter()
                .all(|source| source.is_assignable_to(expected, parents));
        }

        match (self, expected) {
            // Une fonction surchargée convient à un type fonction si UNE de
            // ses signatures y convient.
            (Type::Overloads(signatures), Type::Function(_)) => {
                signatures.iter().any(|signature| {
                    Type::Function(signature.clone()).is_assignable_to(expected, parents)
                })
            }

            // Typage structurel : le record fourni doit avoir TOUS les champs
            // attendus, avec des types compatibles (champs en plus permis).
            (Type::Record(actual), Type::Record(expected)) => {
                expected.iter().all(|(name, expected_type)| {
                    actual
                        .iter()
                        .find(|(actual_name, _)| actual_name == name)
                        .is_some_and(|(_, actual_type)| {
                            actual_type.is_assignable_to(expected_type, parents)
                        })
                })
            }

            (Type::TypeParam(actual), Type::TypeParam(expected)) => actual == expected,

            (Type::TypeParam(_), _) | (_, Type::TypeParam(_)) => false,

            (Type::Named(actual), Type::Named(expected)) => {
                Self::is_named_subtype(actual, expected, parents)
            }

            (Type::Array(actual), Type::Array(expected)) => {
                actual.is_assignable_to(expected, parents)
            }

            (Type::Dict(actual_k, actual_v), Type::Dict(expected_k, expected_v)) => {
                actual_k.is_assignable_to(expected_k, parents)
                    && actual_v.is_assignable_to(expected_v, parents)
            }

            // Un tuple est compatible élément par élément (covariance) et
            // seulement à longueur égale : `(1, "a")` est un `Tuple<float, str>`
            // mais pas un `Tuple<int>`.
            (Type::Tuple(actual), Type::Tuple(expected)) => {
                actual.len() == expected.len()
                    && actual
                        .iter()
                        .zip(expected)
                        .all(|(actual, expected)| actual.is_assignable_to(expected, parents))
            }

            (Type::Set(actual), Type::Set(expected)) => actual.is_assignable_to(expected, parents),
            (Type::SetDynamic, Type::Set(_)) => true,
            (Type::Set(_), Type::SetDynamic) => true,

            (Type::ArrayDynamic, Type::Array(_)) => true,
            (Type::Array(_), Type::ArrayDynamic) => true,
            (Type::DictDynamic, Type::Dict(_, _)) => true,
            (Type::Dict(_, _), Type::DictDynamic) => true,
            (Type::TupleDynamic, Type::Tuple(_)) => true,
            (Type::Tuple(_), Type::TupleDynamic) => true,

            (Type::Function(actual), Type::Function(expected)) => {
                actual.is_async == expected.is_async
                    && actual.generic_params == expected.generic_params
                    && actual.generic_constraints == expected.generic_constraints
                    && actual.params.len() == expected.params.len()
                    && actual
                        .params
                        .iter()
                        .zip(&expected.params)
                        .all(|(actual, expected)| {
                            actual == expected || actual.is_dynamic() || expected.is_dynamic()
                        })
                    && actual
                        .return_type
                        .is_assignable_to(&expected.return_type, parents)
            }

            (
                Type::Generic {
                    name: actual_name,
                    arguments: actual_args,
                },
                Type::Generic {
                    name: expected_name,
                    arguments: expected_args,
                },
            ) => {
                if actual_name != expected_name || actual_args.len() != expected_args.len() {
                    return false;
                }

                // `channel()` sans paramètre explicite produit `Channel<dynamic>`.
                // Une annotation `Channel<T>` peut spécialiser ce canal ; la
                // liaison locale porte ensuite le type statique déclaré.
                if actual_name.eq_ignore_ascii_case("Channel")
                    && actual_args.len() == 1
                    && actual_args[0].is_dynamic()
                {
                    return true;
                }

                actual_args
                    .iter()
                    .zip(expected_args)
                    .all(|(actual, expected)| actual.is_assignable_to(expected, parents))
            }

            _ => false,
        }
    }

    fn is_named_subtype(
        actual: &str,
        expected: &str,
        parents: &impl Fn(&str) -> Vec<String>,
    ) -> bool {
        if actual == expected {
            return true;
        }

        let mut pending = parents(actual);
        let mut visited = std::collections::HashSet::new();

        while let Some(current) = pending.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }

            if current == expected {
                return true;
            }

            pending.extend(parents(&current));
        }

        false
    }

    /// Fusion pour l'inférence d'une expression qui peut avoir deux types.
    /// Une différence non résolue produit `Dynamic` au lieu de rendre un
    /// programme dynamique invalide.
    pub fn merge(&self, other: &Type) -> Type {
        if self == other {
            return self.clone();
        }

        if self.is_dynamic() || other.is_dynamic() {
            return Type::Dynamic;
        }

        // Deux tuples de même longueur se fusionnent élément par élément.
        if let (Type::Tuple(left), Type::Tuple(right)) = (self, other)
            && left.len() == right.len()
        {
            return Type::Tuple(
                left.iter()
                    .zip(right)
                    .map(|(left, right)| left.merge(right))
                    .collect(),
            );
        }

        match (self.numeric_kind(), other.numeric_kind()) {
            (Some(NumericType::Int), Some(NumericType::Int)) => Type::Int,
            (Some(_), Some(_)) => Type::Float,
            _ => Type::Dynamic,
        }
    }

    pub fn element_type(&self) -> Type {
        match self {
            Type::Array(element) => (**element).clone(),
            Type::ArrayDynamic => Type::Dynamic,
            Type::Tuple(elements) => elements
                .iter()
                .cloned()
                .reduce(|a, b| a.merge(&b))
                .unwrap_or(Type::Dynamic),
            Type::TupleDynamic => Type::Dynamic,
            Type::Set(element) => (**element).clone(),
            Type::SetDynamic => Type::Dynamic,
            Type::Range => Type::Float,
            Type::Dict(_, value) => (**value).clone(),
            Type::DictDynamic => Type::Dynamic,
            _ => Type::Dynamic,
        }
    }

    /// Type produit par l'itération runtime de la collection.
    ///
    /// Contrairement à `element_type()`, un dictionnaire produit ses clés
    /// et non ses valeurs, et `Range` produit des entiers.
    pub(crate) fn iterator_element_type(&self) -> Type {
        match self {
            Type::Array(element) => (**element).clone(),
            Type::ArrayDynamic => Type::Dynamic,
            Type::Tuple(elements) => elements
                .iter()
                .cloned()
                .reduce(|a, b| a.merge(&b))
                .unwrap_or(Type::Dynamic),
            Type::TupleDynamic => Type::Dynamic,
            Type::Set(element) => (**element).clone(),
            Type::SetDynamic => Type::Dynamic,
            Type::Dict(key, _) => (**key).clone(),
            Type::DictDynamic => Type::Dynamic,
            Type::Str => Type::Str,
            Type::Range => Type::Int,
            _ => Type::Dynamic,
        }
    }

    /// Nom de remplacement si `name` est une méthode SUPPRIMÉE de l'API
    /// standard des collections, pour un récepteur de ce type.
    pub fn renamed_member(&self, name: &str) -> Option<&'static str> {
        match (self, name) {
            (_, "to_iterator") if self.is_standard_collection() => Some("iter()"),

            // `length` pourrait être une clé de dict : on ne le signale
            // donc PAS sur les dicts (l'appel `d.length()` échoue à
            // l'exécution avec le même indice).
            (
                Type::Array(_)
                | Type::ArrayDynamic
                | Type::Tuple(_)
                | Type::TupleDynamic
                | Type::Set(_)
                | Type::SetDynamic
                | Type::Str,
                "length",
            ) => Some("size()"),
            (Type::Named(type_name), "length") if type_name.eq_ignore_ascii_case("Bytes") => {
                Some("size()")
            }

            (Type::Array(_) | Type::ArrayDynamic, "push") => Some("add(value)"),

            // `Array` s'appelle désormais `List`.
            (Type::Tuple(_) | Type::TupleDynamic | Type::Set(_) | Type::SetDynamic, "to_array") => {
                Some("to_list()")
            }

            (Type::Dict(_, _) | Type::DictDynamic, "has") => Some("contains(key)"),
            (Type::Dict(_, _) | Type::DictDynamic, "items") => Some("entries()"),

            _ => None,
        }
    }

    pub(crate) fn is_standard_collection(&self) -> bool {
        matches!(
            self,
            Type::Array(_)
                | Type::ArrayDynamic
                | Type::Dict(_, _)
                | Type::DictDynamic
                | Type::Tuple(_)
                | Type::TupleDynamic
                | Type::Set(_)
                | Type::SetDynamic
                | Type::Str
                | Type::Range
        )
    }

    /// Signature des méthodes STANDARD d'Array, Dict, Tuple, String et Range
    /// (`size`, `is_empty`, `contains`, `copy`, `clear`, `add`, `remove`,
    /// `get`, `set`, `keys`...), ou `None` pour toute autre méthode (qui
    /// reste alors dynamique).
    ///
    /// À n'utiliser que pour un APPEL : `d.size` sans parenthèses peut être
    /// une clé de dict. Doit rester alignée sur `stdlib::{array,dict,tuple,
    /// string}::dispatch_method` et sur `VirtualMachine::range_method`.
    pub fn collection_member_type(&self, name: &str) -> Option<Type> {
        if !self.is_standard_collection() {
            return None;
        }

        let method = |params: Vec<Type>, result: Type| {
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            }))
        };

        // Commun à toutes les collections.
        match name {
            "size" => return method(vec![], Type::Int),
            "is_empty" => return method(vec![], Type::Bool),
            "to_string" => return method(vec![], Type::Str),
            "iter" => return method(vec![], Type::Dynamic),
            _ => {}
        }

        match self {
            Type::Array(_) | Type::ArrayDynamic => {
                let element = self.element_type();

                match name {
                    "contains" => method(vec![Type::Dynamic], Type::Bool),
                    "to_bytes" if matches!(&element, Type::Int | Type::Dynamic) => {
                        method(vec![], Type::Named("Bytes".into()))
                    }
                    "copy" => method(vec![], self.clone()),
                    "clear" => method(vec![], Type::None),
                    "add" | "remove" => method(vec![Type::Dynamic], Type::Bool),
                    "remove_at" | "get" => method(vec![Type::Dynamic], element),
                    "first" | "last" | "pop" => method(vec![], element),
                    "index_of" => method(vec![Type::Dynamic], Type::Int),
                    _ => None,
                }
            }

            Type::Dict(_, _) | Type::DictDynamic => {
                let key = self.key_type();
                let value = self.element_type();

                match name {
                    // Pour un dict, `contains` teste l'existence d'une CLÉ.
                    "contains" => method(vec![Type::Dynamic], Type::Bool),
                    "copy" => method(vec![], self.clone()),
                    "clear" => method(vec![], Type::None),
                    "get" | "remove" => method(vec![Type::Dynamic], value),
                    "set" => method(vec![Type::Dynamic, Type::Dynamic], Type::None),
                    "keys" => method(vec![], Type::Array(Box::new(key))),
                    "values" => method(vec![], Type::Array(Box::new(value))),
                    "entries" => method(
                        vec![],
                        Type::Array(Box::new(Type::Array(Box::new(Type::Dynamic)))),
                    ),
                    _ => None,
                }
            }

            // Un tuple est immuable : ni add, ni remove, ni clear, ni copy.
            Type::Tuple(_) | Type::TupleDynamic => {
                let element = self.element_type();

                match name {
                    "contains" => method(vec![Type::Dynamic], Type::Bool),
                    "get" => method(vec![Type::Dynamic], element),
                    "first" | "last" => method(vec![], element),
                    "index_of" => method(vec![Type::Dynamic], Type::Int),
                    "to_list" => method(vec![], Type::Array(Box::new(element))),
                    _ => None,
                }
            }

            Type::Str => match name {
                "contains" => method(vec![Type::Dynamic], Type::Bool),
                "to_bytes" => method(vec![], Type::Named("Bytes".into())),
                _ => None,
            },

            Type::Range => match name {
                "start" | "stop" | "step" => method(vec![], Type::Int),
                _ => None,
            },

            _ => None,
        }
    }

    /// Signatures statiques de l’objet immuable `Bytes` (octets UTF-8 bruts).
    pub fn bytes_member_type(&self, name: &str) -> Option<Type> {
        if !matches!(self, Type::Named(type_name) if type_name.eq_ignore_ascii_case("Bytes")) {
            return None;
        }

        let function = |result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(result),
            })
        };
        let method = |params: Vec<Type>, result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            })
        };

        match name {
            "to_utf8" => Some(function(Type::Str)),
            "size" => Some(function(Type::Int)),
            "is_empty" => Some(function(Type::Bool)),
            "to_list" => Some(function(Type::Array(Box::new(Type::Int)))),
            "get" | "byte_at" => Some(method(vec![Type::Int], Type::Int)),
            "to_string" => Some(function(Type::Str)),
            _ => None,
        }
    }

    /// Signatures statiques de `Channel<T>`.
    pub fn channel_member_type(&self, name: &str) -> Option<Type> {
        let element_type = match self {
            Type::Generic { name, arguments }
                if name.eq_ignore_ascii_case("Channel") && arguments.len() == 1 =>
            {
                arguments[0].clone()
            }
            _ => return None,
        };

        let function = |params: Vec<Type>, result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            })
        };

        match name {
            "send" => Some(function(vec![element_type.clone()], Type::None)),
            "try_send" => Some(function(vec![element_type.clone()], Type::Bool)),
            "recv" => Some(function(vec![], element_type.clone())),
            "try_recv" => Some(function(
                vec![],
                Type::Generic {
                    name: "Option".into(),
                    arguments: vec![element_type],
                },
            )),
            "size" => Some(function(vec![], Type::Int)),
            "capacity" => Some(function(
                vec![],
                Type::Generic {
                    name: "Option".into(),
                    arguments: vec![Type::Int],
                },
            )),
            "is_full" => Some(function(vec![], Type::Bool)),
            "is_empty" => Some(function(vec![], Type::Bool)),
            "close" => Some(function(vec![], Type::None)),
            "is_closed" => Some(function(vec![], Type::Bool)),
            _ => None,
        }
    }

    /// Signatures statiques de `Mutex`.
    pub fn mutex_member_type(&self, name: &str) -> Option<Type> {
        if !matches!(self, Type::Named(type_name) if type_name.eq_ignore_ascii_case("Mutex")) {
            return None;
        }

        let function = |result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(result),
            })
        };

        match name {
            "lock" | "unlock" => Some(function(Type::None)),
            "try_lock" | "is_locked" => Some(function(Type::Bool)),
            _ => None,
        }
    }

    /// Signatures statiques de `Semaphore`.
    pub fn semaphore_member_type(&self, name: &str) -> Option<Type> {
        if !matches!(self, Type::Named(type_name) if type_name.eq_ignore_ascii_case("Semaphore")) {
            return None;
        }

        let function = |result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(result),
            })
        };

        match name {
            "acquire" | "release" => Some(function(Type::None)),
            "try_acquire" => Some(function(Type::Bool)),
            "available" | "capacity" => Some(function(Type::Int)),
            _ => None,
        }
    }

    /// Signatures statiques de `WaitGroup`.
    pub fn wait_group_member_type(&self, name: &str) -> Option<Type> {
        if !matches!(self, Type::Named(type_name) if type_name.eq_ignore_ascii_case("WaitGroup")) {
            return None;
        }

        let function = |params: Vec<Type>, result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            })
        };

        match name {
            "add" => Some(function(vec![Type::Int], Type::None)),
            "done" | "wait" => Some(function(vec![], Type::None)),
            "count" => Some(function(vec![], Type::Int)),
            "is_done" => Some(function(vec![], Type::Bool)),
            _ => None,
        }
    }

    /// Signatures statiques de `Barrier`.
    pub fn barrier_member_type(&self, name: &str) -> Option<Type> {
        if !matches!(self, Type::Named(type_name) if type_name.eq_ignore_ascii_case("Barrier")) {
            return None;
        }

        let function = |result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(result),
            })
        };

        match name {
            "wait" => Some(function(Type::None)),
            "parties" | "arrived" | "generation" => Some(function(Type::Int)),
            "is_broken" => Some(function(Type::Bool)),
            _ => None,
        }
    }

    /// Signatures statiques de `RwLock`.
    pub fn rwlock_member_type(&self, name: &str) -> Option<Type> {
        if !matches!(self, Type::Named(type_name) if type_name.eq_ignore_ascii_case("RwLock")) {
            return None;
        }

        let function = |result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(result),
            })
        };

        match name {
            "read_lock" | "write_lock" | "read_unlock" | "write_unlock" => {
                Some(function(Type::None))
            }
            "try_read_lock" | "try_write_lock" | "is_read_locked" | "is_write_locked" => {
                Some(function(Type::Bool))
            }
            "reader_count" => Some(function(Type::Int)),
            _ => None,
        }
    }

    /// Signatures statiques de `Event`.
    pub fn event_member_type(&self, name: &str) -> Option<Type> {
        if !matches!(self, Type::Named(type_name) if type_name.eq_ignore_ascii_case("Event")) {
            return None;
        }

        let function = |result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(result),
            })
        };

        match name {
            "wait" | "set" | "reset" => Some(function(Type::None)),
            "is_set" => Some(function(Type::Bool)),
            _ => None,
        }
    }

    /// Signatures statiques de `Condvar`.
    pub fn condvar_member_type(&self, name: &str) -> Option<Type> {
        if !matches!(self, Type::Named(type_name) if type_name.eq_ignore_ascii_case("Condvar")) {
            return None;
        }

        let function = |result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(result),
            })
        };

        match name {
            "wait" | "notify_one" | "notify_all" => Some(function(Type::None)),
            "waiter_count" => Some(function(Type::Int)),
            _ => None,
        }
    }

    /// Signatures statiques de `Task<T>`.
    pub fn task_member_type(&self, name: &str) -> Option<Type> {
        let result_type = match self {
            Type::Generic { name, arguments }
                if name.eq_ignore_ascii_case("Task") && arguments.len() == 1 =>
            {
                arguments[0].clone()
            }
            _ => return None,
        };

        let function = |result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(result),
            })
        };

        match name {
            "join" => Some(function(result_type)),
            "status" => Some(function(Type::Str)),
            "is_done" => Some(function(Type::Bool)),
            "cancel" => Some(function(Type::None)),
            _ => None,
        }
    }

    /// Signatures statiques des handles persistants de `std.io`.
    pub fn io_file_member_type(&self, name: &str) -> Option<Type> {
        let function = |params: Vec<Type>, result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            })
        };
        let file = || Type::Named("File".into());
        let options = || Type::Named("OpenOptions".into());
        let option = |inner: Type| Type::Generic {
            name: "Option".into(),
            arguments: vec![inner],
        };
        let bytes = || {
            Type::union_of(vec![
                Type::Str,
                Type::Array(Box::new(Type::Int)),
                Type::TupleDynamic,
            ])
        };

        match self {
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("File") => match name {
                "read" => Some(function(vec![Type::Int], Type::Array(Box::new(Type::Int)))),
                "read_to_end" => Some(function(vec![], Type::Array(Box::new(Type::Int)))),
                "read_to_string" => Some(function(vec![], Type::Str)),
                "write" => Some(function(vec![bytes()], Type::Int)),
                "write_all" => Some(function(vec![bytes()], Type::None)),
                "flush" | "sync_all" | "sync_data" | "close" => Some(function(vec![], Type::None)),
                "seek" => Some(function(
                    vec![Type::Int, Type::Named("SeekFrom".into())],
                    Type::Int,
                )),
                "stream_position" => Some(function(vec![], Type::Int)),
                "set_len" => Some(function(vec![Type::Int], Type::None)),
                "metadata" => Some(function(
                    vec![],
                    Type::Record(vec![
                        ("size".into(), Type::Int),
                        ("is_file".into(), Type::Bool),
                        ("is_dir".into(), Type::Bool),
                        ("readonly".into(), Type::Bool),
                    ]),
                )),
                "try_clone" => Some(function(vec![], file())),
                "is_closed" => Some(function(vec![], Type::Bool)),
                "path" => Some(function(vec![], Type::Str)),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("OpenOptions") => match name {
                "read" | "write" | "append" | "truncate" | "create" | "create_new" => {
                    Some(function(vec![Type::Bool], options()))
                }
                "open" => Some(function(vec![Type::Str], file())),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("BufReader") => match name {
                "read" => Some(function(vec![Type::Int], Type::Array(Box::new(Type::Int)))),
                "read_line" => Some(function(vec![], option(Type::Str))),
                "read_to_string" => Some(function(vec![], Type::Str)),
                "read_to_end" => Some(function(vec![], Type::Array(Box::new(Type::Int)))),
                "buffer" => Some(function(vec![], Type::Array(Box::new(Type::Int)))),
                "seek" => Some(function(
                    vec![Type::Int, Type::Named("SeekFrom".into())],
                    Type::Int,
                )),
                "stream_position" | "buffer_capacity" => Some(function(vec![], Type::Int)),
                "close" => Some(function(vec![], Type::None)),
                "is_closed" => Some(function(vec![], Type::Bool)),
                "path" => Some(function(vec![], Type::Str)),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("BufWriter") => match name {
                "write" => Some(function(vec![bytes()], Type::Int)),
                "write_all" | "flush" | "sync_all" | "close" => Some(function(
                    if name == "write_all" {
                        vec![bytes()]
                    } else {
                        vec![]
                    },
                    Type::None,
                )),
                "buffer_capacity" => Some(function(vec![], Type::Int)),
                "is_closed" => Some(function(vec![], Type::Bool)),
                "path" => Some(function(vec![], Type::Str)),
                _ => None,
            },
            _ => None,
        }
    }

    /// Signatures statiques des primitives réseau (`std::net` adaptées à Kastel).
    pub fn network_member_type(&self, name: &str) -> Option<Type> {
        let function = |params: Vec<Type>, result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            })
        };
        let option = |inner: Type| Type::Generic {
            name: "Option".into(),
            arguments: vec![inner],
        };
        let byte_sequence =
            || Type::union_of(vec![Type::Array(Box::new(Type::Int)), Type::TupleDynamic]);
        let stream = || Type::Named("TcpStream".into());
        let listener = || Type::Named("TcpListener".into());
        let udp = || Type::Named("UdpSocket".into());
        let ip = || Type::Named("IpAddr".into());
        let ipv4 = || Type::Named("Ipv4Addr".into());
        let ipv6 = || Type::Named("Ipv6Addr".into());
        let socket_addr = || Type::Named("SocketAddr".into());

        match self {
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("TcpStream") => match name {
                "read" | "peek" => Some(function(
                    vec![Type::Int],
                    option(Type::Array(Box::new(Type::Int))),
                )),
                "write" => Some(function(vec![byte_sequence()], Type::Int)),
                "shutdown" => Some(function(vec![Type::Str], Type::None)),
                "set_nodelay" | "set_nonblocking" => Some(function(vec![Type::Bool], Type::None)),
                "nodelay" | "is_nonblocking" | "is_closed" => Some(function(vec![], Type::Bool)),
                "set_ttl" => Some(function(vec![Type::Int], Type::None)),
                "ttl" => Some(function(vec![], Type::Int)),
                "set_read_timeout" | "set_write_timeout" => {
                    Some(function(vec![option(Type::Int)], Type::None))
                }
                "read_timeout" | "write_timeout" => Some(function(vec![], option(Type::Int))),
                "take_error" => Some(function(vec![], option(Type::Str))),
                "try_clone" => Some(function(vec![], stream())),
                "local_addr" | "peer_addr" => Some(function(vec![], Type::Str)),
                "local_socket_addr" | "peer_socket_addr" => Some(function(vec![], socket_addr())),
                "close" => Some(function(vec![], Type::None)),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("TcpListener") => match name {
                "accept" => Some(function(vec![], option(stream()))),
                "accept_available" => {
                    Some(function(vec![Type::Int], Type::Array(Box::new(stream()))))
                }
                "try_clone" => Some(function(vec![], listener())),
                "set_ttl" => Some(function(vec![Type::Int], Type::None)),
                "ttl" => Some(function(vec![], Type::Int)),
                "set_nonblocking" => Some(function(vec![Type::Bool], Type::None)),
                "is_nonblocking" | "is_closed" => Some(function(vec![], Type::Bool)),
                "take_error" => Some(function(vec![], option(Type::Str))),
                "local_addr" => Some(function(vec![], Type::Str)),
                "local_socket_addr" => Some(function(vec![], socket_addr())),
                "close" => Some(function(vec![], Type::None)),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("UdpSocket") => match name {
                "send_to" => Some(function(
                    vec![byte_sequence(), Type::Str, Type::Int],
                    Type::Int,
                )),
                "send_to_addr" => Some(function(vec![byte_sequence(), socket_addr()], Type::Int)),
                "recv_from" => Some(function(
                    vec![Type::Int],
                    option(Type::Tuple(vec![
                        Type::Array(Box::new(Type::Int)),
                        Type::Str,
                        Type::Int,
                    ])),
                )),
                "recv_from_addr" | "peek_from" => Some(function(
                    vec![Type::Int],
                    option(Type::Tuple(vec![
                        Type::Array(Box::new(Type::Int)),
                        socket_addr(),
                    ])),
                )),
                "connect" => Some(function(vec![Type::Str, Type::Int], Type::None)),
                "connect_addr" => Some(function(vec![socket_addr()], Type::None)),
                "send" => Some(function(vec![byte_sequence()], Type::Int)),
                "recv" | "peek" => Some(function(
                    vec![Type::Int],
                    option(Type::Array(Box::new(Type::Int))),
                )),
                "peer_addr" | "local_addr" => Some(function(vec![], Type::Str)),
                "peer_socket_addr" | "local_socket_addr" => Some(function(vec![], socket_addr())),
                "try_clone" => Some(function(vec![], udp())),
                "set_nonblocking" | "set_broadcast" => Some(function(vec![Type::Bool], Type::None)),
                "is_nonblocking" | "broadcast" | "is_closed" => Some(function(vec![], Type::Bool)),
                "set_read_timeout" | "set_write_timeout" => {
                    Some(function(vec![option(Type::Int)], Type::None))
                }
                "read_timeout" | "write_timeout" => Some(function(vec![], option(Type::Int))),
                "take_error" => Some(function(vec![], option(Type::Str))),
                "set_ttl" | "set_multicast_ttl_v4" => Some(function(vec![Type::Int], Type::None)),
                "ttl" | "multicast_ttl_v4" => Some(function(vec![], Type::Int)),
                "set_multicast_loop_v4" | "set_multicast_loop_v6" => {
                    Some(function(vec![Type::Bool], Type::None))
                }
                "multicast_loop_v4" | "multicast_loop_v6" => Some(function(vec![], Type::Bool)),
                "join_multicast_v4" | "leave_multicast_v4" => {
                    Some(function(vec![ipv4(), ipv4()], Type::None))
                }
                "join_multicast_v6" | "leave_multicast_v6" => {
                    Some(function(vec![ipv6(), Type::Int], Type::None))
                }
                "close" => Some(function(vec![], Type::None)),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("IpAddr") => match name {
                "is_v4" | "is_v6" | "is_unspecified" | "is_loopback" | "is_multicast" => {
                    Some(function(vec![], Type::Bool))
                }
                "to_canonical" => Some(function(vec![], ip())),
                "as_ipv4" => Some(function(vec![], option(ipv4()))),
                "as_ipv6" => Some(function(vec![], option(ipv6()))),
                "to_string" => Some(function(vec![], Type::Str)),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("Ipv4Addr") => match name {
                "octets" => Some(function(vec![], Type::Array(Box::new(Type::Int)))),
                "to_bits" => Some(function(vec![], Type::Int)),
                "is_broadcast" | "is_link_local" | "is_loopback" | "is_multicast"
                | "is_private" | "is_documentation" | "is_unspecified" => {
                    Some(function(vec![], Type::Bool))
                }
                "to_ipv6_compatible" | "to_ipv6_mapped" => Some(function(vec![], ipv6())),
                "to_ip" => Some(function(vec![], ip())),
                "to_string" => Some(function(vec![], Type::Str)),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("Ipv6Addr") => match name {
                "segments" | "octets" => Some(function(vec![], Type::Array(Box::new(Type::Int)))),
                "is_loopback"
                | "is_multicast"
                | "is_unique_local"
                | "is_unicast_link_local"
                | "is_unspecified"
                | "is_ipv4_mapped" => Some(function(vec![], Type::Bool)),
                "to_ipv4" => Some(function(vec![], option(ipv4()))),
                "to_ip" | "to_canonical" => Some(function(vec![], ip())),
                "to_string" => Some(function(vec![], Type::Str)),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("SocketAddr") => match name {
                "ip" => Some(function(vec![], ip())),
                "port" => Some(function(vec![], Type::Int)),
                "is_ipv4" | "is_ipv6" => Some(function(vec![], Type::Bool)),
                "as_v4" => Some(function(vec![], option(Type::Named("SocketAddrV4".into())))),
                "as_v6" => Some(function(vec![], option(Type::Named("SocketAddrV6".into())))),
                "set_ip" => Some(function(vec![ip()], Type::None)),
                "set_port" => Some(function(vec![Type::Int], Type::None)),
                "to_string" => Some(function(vec![], Type::Str)),
                _ => None,
            },
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("SocketAddrV4") => {
                match name {
                    "ip" => Some(function(vec![], ipv4())),
                    "port" => Some(function(vec![], Type::Int)),
                    "set_ip" => Some(function(vec![ipv4()], Type::None)),
                    "set_port" => Some(function(vec![Type::Int], Type::None)),
                    "to_socket_addr" => Some(function(vec![], socket_addr())),
                    "to_string" => Some(function(vec![], Type::Str)),
                    _ => None,
                }
            }
            Type::Named(type_name) if type_name.eq_ignore_ascii_case("SocketAddrV6") => {
                match name {
                    "ip" => Some(function(vec![], ipv6())),
                    "port" | "flowinfo" | "scope_id" => Some(function(vec![], Type::Int)),
                    "set_ip" => Some(function(vec![ipv6()], Type::None)),
                    "set_port" | "set_flowinfo" | "set_scope_id" => {
                        Some(function(vec![Type::Int], Type::None))
                    }
                    "to_socket_addr" => Some(function(vec![], socket_addr())),
                    "to_string" => Some(function(vec![], Type::Str)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Signatures statiques des opérations fondamentales de `Option<T>` et `Result<T,E>`.
    pub fn option_result_member_type(&self, name: &str) -> Option<Type> {
        let function = |generic_params: &[&str], params: Vec<Type>, result: Type| {
            Type::Function(FunctionType {
                generic_params: generic_params
                    .iter()
                    .map(|name| (*name).to_string())
                    .collect(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            })
        };

        let option_element = match self {
            Type::Generic { name, arguments }
                if name.eq_ignore_ascii_case("Option") && arguments.len() == 1 =>
            {
                Some(arguments[0].clone())
            }
            Type::None => Some(Type::Dynamic),
            _ => None,
        };

        if let Some(element) = option_element {
            let signature = match name {
                "is_some" | "is_none" => function(&[], vec![], Type::Bool),

                "unwrap" => function(&[], vec![], element.clone()),

                "expect" => function(&[], vec![Type::Str], element.clone()),

                "unwrap_or" => function(&[], vec![element.clone()], element.clone()),

                "map" => {
                    let mapped = Type::TypeParam("U".into());
                    let callback = Type::Function(FunctionType {
                        generic_params: Vec::new(),
                        is_async: false,
                        generic_constraints: Vec::new(),
                        params: vec![element.clone()],
                        return_type: Box::new(mapped.clone()),
                    });

                    function(
                        &["U"],
                        vec![callback],
                        Type::Generic {
                            name: "Option".into(),
                            arguments: vec![mapped],
                        },
                    )
                }

                "and_then" => {
                    let mapped = Type::TypeParam("U".into());
                    let callback = Type::Function(FunctionType {
                        generic_params: Vec::new(),
                        is_async: false,
                        generic_constraints: Vec::new(),
                        params: vec![element.clone()],
                        return_type: Box::new(Type::Generic {
                            name: "Option".into(),
                            arguments: vec![mapped.clone()],
                        }),
                    });

                    function(
                        &["U"],
                        vec![callback],
                        Type::Generic {
                            name: "Option".into(),
                            arguments: vec![mapped],
                        },
                    )
                }

                "ok_or" => {
                    let error = Type::TypeParam("E".into());
                    function(
                        &["E"],
                        vec![error.clone()],
                        Type::Generic {
                            name: "Result".into(),
                            arguments: vec![element.clone(), error],
                        },
                    )
                }

                "to_string" => function(&[], vec![], Type::Str),

                _ => return None,
            };

            return Some(signature);
        }

        let (ok_type, err_type) = match self {
            Type::Generic { name, arguments }
                if name.eq_ignore_ascii_case("Result") && arguments.len() == 2 =>
            {
                (arguments[0].clone(), arguments[1].clone())
            }
            _ => return None,
        };

        let signature = match name {
            "is_ok" | "is_err" => function(&[], vec![], Type::Bool),

            "unwrap" => function(&[], vec![], ok_type.clone()),

            "expect" => function(&[], vec![Type::Str], ok_type.clone()),

            "unwrap_err" => function(&[], vec![], err_type.clone()),

            "expect_err" => function(&[], vec![Type::Str], err_type.clone()),

            "unwrap_or" => function(&[], vec![ok_type.clone()], ok_type.clone()),

            "map" => {
                let mapped = Type::TypeParam("U".into());
                let callback = Type::Function(FunctionType {
                    generic_params: Vec::new(),
                    is_async: false,
                    generic_constraints: Vec::new(),
                    params: vec![ok_type.clone()],
                    return_type: Box::new(mapped.clone()),
                });

                function(
                    &["U"],
                    vec![callback],
                    Type::Generic {
                        name: "Result".into(),
                        arguments: vec![mapped, err_type.clone()],
                    },
                )
            }

            "map_err" => {
                let mapped = Type::TypeParam("U".into());
                let callback = Type::Function(FunctionType {
                    generic_params: Vec::new(),
                    is_async: false,
                    generic_constraints: Vec::new(),
                    params: vec![err_type.clone()],
                    return_type: Box::new(mapped.clone()),
                });

                function(
                    &["U"],
                    vec![callback],
                    Type::Generic {
                        name: "Result".into(),
                        arguments: vec![ok_type.clone(), mapped],
                    },
                )
            }

            "and_then" => {
                let mapped = Type::TypeParam("U".into());
                let callback = Type::Function(FunctionType {
                    generic_params: Vec::new(),
                    is_async: false,
                    generic_constraints: Vec::new(),
                    params: vec![ok_type.clone()],
                    return_type: Box::new(Type::Generic {
                        name: "Result".into(),
                        arguments: vec![mapped.clone(), err_type.clone()],
                    }),
                });

                function(
                    &["U"],
                    vec![callback],
                    Type::Generic {
                        name: "Result".into(),
                        arguments: vec![mapped, err_type.clone()],
                    },
                )
            }

            "ok" => function(
                &[],
                vec![],
                Type::Generic {
                    name: "Option".into(),
                    arguments: vec![ok_type.clone()],
                },
            ),

            "err" => function(
                &[],
                vec![],
                Type::Generic {
                    name: "Option".into(),
                    arguments: vec![err_type.clone()],
                },
            ),

            "to_string" => function(&[], vec![], Type::Str),

            _ => return None,
        };

        Some(signature)
    }

    /// Type des méthodes d'introspection d'un record (`p.keys()`, `p.copy()`),
    /// ou `None`. Un CHAMP de même nom l'emporte (voir `member_type`).
    pub fn record_method_type(&self, name: &str) -> Option<Type> {
        let Type::Record(fields) = self else {
            return None;
        };

        let method = |params: Vec<Type>, result: Type| {
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            }))
        };

        match name {
            "keys" => method(vec![], Type::Array(Box::new(Type::Str))),

            "values" => method(
                vec![],
                Type::Array(Box::new(Type::union_of(
                    fields.iter().map(|(_, field)| field.clone()).collect(),
                ))),
            ),

            "entries" => method(
                vec![],
                Type::Array(Box::new(Type::Array(Box::new(Type::Dynamic)))),
            ),

            "copy" => method(vec![], self.clone()),
            "to_string" => method(vec![], Type::Str),

            _ => None,
        }
    }

    /// Type d'une méthode d'ensemble (`s.add`, `s.union`...), ou `None` si
    /// `self` n'est pas un ensemble ou si la méthode n'existe pas.
    ///
    /// Cette table doit rester alignée sur `stdlib::set::dispatch_method`.
    pub fn set_member_type(&self, name: &str) -> Option<Type> {
        let element = match self {
            Type::Set(element) => (**element).clone(),
            Type::SetDynamic => Type::Dynamic,
            _ => return None,
        };

        let method = |params: Vec<Type>, result: Type| {
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            }))
        };

        match name {
            // `add` protège le type d'élément ; `contains`/`remove` acceptent
            // n'importe quelle valeur (tester l'appartenance est toujours
            // légitime).
            "add" => method(vec![element], Type::Bool),
            "remove" | "contains" => method(vec![Type::Dynamic], Type::Bool),

            "size" => method(vec![], Type::Int),
            "is_empty" => method(vec![], Type::Bool),
            "clear" => method(vec![], Type::None),
            "copy" => method(vec![], self.clone()),
            "to_list" => method(vec![], Type::Array(Box::new(element))),
            "to_string" => method(vec![], Type::Str),
            "iter" => method(vec![], Type::Dynamic),

            "union" | "intersection" | "difference" | "symmetric_difference" => {
                method(vec![Type::Dynamic], self.clone())
            }

            "is_subset" | "is_superset" | "equals" => method(vec![Type::Dynamic], Type::Bool),

            _ => None,
        }
    }

    pub fn key_type(&self) -> Type {
        match self {
            Type::Dict(key, _) => (**key).clone(),
            Type::DictDynamic => Type::Dynamic,
            _ => Type::Dynamic,
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Int => write!(f, "int"),
            Type::Float => write!(f, "float"),
            Type::Str => write!(f, "str"),
            Type::Bool => write!(f, "bool"),
            Type::None => write!(f, "None"),
            Type::Array(element) => write!(f, "List<{element}>"),
            Type::Record(fields) => {
                write!(f, "{{ ")?;
                for (index, (name, field)) in fields.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{name}: {field}")?;
                }
                write!(f, " }}")
            }
            Type::Overloads(signatures) => {
                write!(f, "function ({} surcharges)", signatures.len())
            }
            Type::Union(members) => {
                for (index, member) in members.iter().enumerate() {
                    if index > 0 {
                        write!(f, " | ")?;
                    }
                    write!(f, "{member}")?;
                }
                Ok(())
            }
            Type::Dict(key, value) => write!(f, "Dict<{key}, {value}>"),
            Type::Tuple(elements) => {
                write!(f, "Tuple<")?;
                for (index, element) in elements.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{element}")?;
                }
                write!(f, ">")
            }
            Type::Set(element) => write!(f, "Set<{element}>"),
            Type::SetDynamic => write!(f, "Set"),
            Type::ArrayDynamic => write!(f, "List"),
            Type::DictDynamic => write!(f, "Dict"),
            Type::TupleDynamic => write!(f, "Tuple"),
            Type::Range => write!(f, "Range"),
            Type::Function(function) => {
                write!(f, "(")?;
                for (index, parameter) in function.params.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{parameter}")?;
                }
                write!(f, ") -> {}", function.return_type)
            }
            Type::Named(name) => write!(f, "{name}"),
            Type::TypeParam(name) => write!(f, "{name}"),
            Type::SelfType => write!(f, "Self"),
            Type::Generic { name, arguments } => {
                write!(f, "{name}<")?;
                for (index, argument) in arguments.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{argument}")?;
                }
                write!(f, ">")
            }
            Type::Module(_) => write!(f, "module"),
            Type::Dynamic => write!(f, "dynamic"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::ast::TypeExpr;

    fn named(name: &str) -> TypeExpr {
        TypeExpr::Named(name.to_string())
    }

    #[test]
    fn string_bytes_methods_have_concrete_signatures() {
        let string = Type::Str;
        let to_bytes = string
            .collection_member_type("to_bytes")
            .expect("str.to_bytes");
        let Type::Function(to_bytes) = to_bytes else {
            panic!("function expected")
        };
        assert_eq!(*to_bytes.return_type, Type::Named("Bytes".into()));

        let list_of_int = Type::Array(Box::new(Type::Int));
        let list_to_bytes = list_of_int
            .collection_member_type("to_bytes")
            .expect("List<int>.to_bytes");
        let Type::Function(list_to_bytes) = list_to_bytes else {
            panic!("function expected")
        };
        assert_eq!(*list_to_bytes.return_type, Type::Named("Bytes".into()));

        let bytes = Type::Named("Bytes".into());
        let to_utf8 = bytes.bytes_member_type("to_utf8").expect("Bytes.to_utf8");
        let Type::Function(to_utf8) = to_utf8 else {
            panic!("function expected")
        };
        assert_eq!(*to_utf8.return_type, Type::Str);
    }

    #[test]
    fn network_member_signatures_are_concrete() {
        let stream = Type::Named("TcpStream".into());
        assert_eq!(
            stream.network_member_type("read"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::Int],
                return_type: Box::new(Type::Generic {
                    name: "Option".into(),
                    arguments: vec![Type::Array(Box::new(Type::Int))],
                }),
            }))
        );

        let socket = Type::Named("SocketAddr".into());
        assert_eq!(
            socket.network_member_type("port"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(Type::Int),
            }))
        );

        let udp = Type::Named("UdpSocket".into());
        assert_eq!(
            udp.network_member_type("recv_from_addr"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::Int],
                return_type: Box::new(Type::Generic {
                    name: "Option".into(),
                    arguments: vec![Type::Tuple(vec![
                        Type::Array(Box::new(Type::Int)),
                        Type::Named("SocketAddr".into()),
                    ])],
                }),
            }))
        );
    }

    #[test]
    fn maps_primitive_names() {
        assert_eq!(Type::from_annotation(Some(&named("int"))), Type::Int);
        assert_eq!(Type::from_annotation(Some(&named("float"))), Type::Float);
        assert_eq!(Type::from_annotation(Some(&named("str"))), Type::Str);
        assert_eq!(Type::from_annotation(Some(&named("bool"))), Type::Bool);
    }

    #[test]
    fn maps_missing_annotation_to_dynamic() {
        assert_eq!(Type::from_annotation(None), Type::Dynamic);
    }

    #[test]
    fn maps_tuple_type_expression() {
        let expr = TypeExpr::Tuple(vec![named("int"), named("str")]);

        assert_eq!(
            Type::from_annotation(Some(&expr)),
            Type::Tuple(vec![Type::Int, Type::Str])
        );
    }

    #[test]
    fn maps_function_type_expression() {
        let expr = TypeExpr::Function {
            params: vec![named("int"), named("str")],
            return_type: Box::new(named("bool")),
        };

        assert_eq!(
            Type::from_type_expr(&expr),
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::Int, Type::Str],
                return_type: Box::new(Type::Bool),
            })
        );
    }

    #[test]
    fn maps_generic_dict() {
        let expr = TypeExpr::Generic {
            name: "Dict".to_string(),
            arguments: vec![named("str"), named("int")],
        };

        assert_eq!(
            Type::from_type_expr(&expr),
            Type::Dict(Box::new(Type::Str), Box::new(Type::Int))
        );
    }

    #[test]
    fn unions_are_normalised_and_assignability_follows_membership() {
        let parents = |_name: &str| Vec::<String>::new();
        let number = Type::union_of(vec![Type::Int, Type::Float]);

        // Aplatie, sans doublon ; un seul membre = ce membre.
        assert_eq!(
            Type::union_of(vec![number.clone(), Type::Float, Type::Str]),
            Type::Union(vec![Type::Int, Type::Float, Type::Str])
        );
        assert_eq!(Type::union_of(vec![Type::Int, Type::Int]), Type::Int);
        assert_eq!(
            Type::union_of(vec![Type::Int, Type::Dynamic]),
            Type::Dynamic
        );

        assert!(Type::Int.is_assignable_to(&number, &parents));
        assert!(Type::Float.is_assignable_to(&number, &parents));
        assert!(!Type::Str.is_assignable_to(&number, &parents));

        // Une union fournie doit voir chaque membre convenir.
        assert!(number.is_assignable_to(&Type::Float, &parents));
        assert!(!number.is_assignable_to(&Type::Int, &parents));
        assert!(number.is_assignable_to(&number, &parents));

        assert_eq!(number.to_string(), "int | float");
    }

    #[test]
    fn records_are_structural_and_width_subtyping_applies() {
        let parents = |_name: &str| Vec::<String>::new();

        let person = Type::Record(vec![
            ("name".to_string(), Type::Str),
            ("age".to_string(), Type::Int),
        ]);
        let wider = Type::Record(vec![
            ("age".to_string(), Type::Int),
            ("name".to_string(), Type::Str),
            ("city".to_string(), Type::Str),
        ]);
        let missing = Type::Record(vec![("name".to_string(), Type::Str)]);

        // Ordre des champs indifférent ; champs en plus permis.
        assert!(wider.is_assignable_to(&person, &parents));
        assert!(!missing.is_assignable_to(&person, &parents));

        assert_eq!(person.to_string(), "{ name: str, age: int }");
    }

    #[test]
    fn tuples_are_covariant_and_length_checked() {
        let parents = |_name: &str| Vec::<String>::new();
        let int_str = Type::Tuple(vec![Type::Int, Type::Str]);
        let float_str = Type::Tuple(vec![Type::Float, Type::Str]);
        let single = Type::Tuple(vec![Type::Int]);

        assert!(int_str.is_assignable_to(&float_str, &parents));
        assert!(!float_str.is_assignable_to(&int_str, &parents));
        assert!(!int_str.is_assignable_to(&single, &parents));
        assert!(int_str.is_assignable_to(&Type::TupleDynamic, &parents));
    }

    #[test]
    fn tuples_merge_element_by_element() {
        let left = Type::Tuple(vec![Type::Int, Type::Int]);
        let right = Type::Tuple(vec![Type::Float, Type::Int]);

        assert_eq!(
            left.merge(&right),
            Type::Tuple(vec![Type::Float, Type::Int])
        );
    }

    #[test]
    fn file_and_open_options_member_signatures_are_concrete() {
        let file = Type::Named("File".into());
        let options = Type::Named("OpenOptions".into());

        assert_eq!(
            file.io_file_member_type("read_to_string"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(Type::Str),
            }))
        );
        assert_eq!(
            file.io_file_member_type("seek"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::Int, Type::Named("SeekFrom".into())],
                return_type: Box::new(Type::Int),
            }))
        );
        assert_eq!(
            options.io_file_member_type("open"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::Str],
                return_type: Box::new(Type::Named("File".into())),
            }))
        );
        let reader = Type::Named("BufReader".into());
        assert_eq!(
            reader.io_file_member_type("read_line"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![],
                return_type: Box::new(Type::Generic {
                    name: "Option".into(),
                    arguments: vec![Type::Str],
                }),
            }))
        );
        assert_eq!(
            reader.io_file_member_type("read_to_string"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![],
                return_type: Box::new(Type::Str),
            }))
        );
        assert_eq!(
            reader.io_file_member_type("read_to_end"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![],
                return_type: Box::new(Type::Array(Box::new(Type::Int))),
            }))
        );
        let writer = Type::Named("BufWriter".into());
        assert_eq!(
            writer.io_file_member_type("write_all"),
            Some(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::union_of(vec![
                    Type::Str,
                    Type::Array(Box::new(Type::Int)),
                    Type::TupleDynamic,
                ])],
                return_type: Box::new(Type::None),
            }))
        );
    }

    #[test]
    fn module_types_are_equal_by_path() {
        let parents = |_name: &str| Vec::<String>::new();
        let left = Type::Module("/tmp/math.ks".into());
        let same = Type::Module("/tmp/math.ks".into());
        let other = Type::Module("/tmp/other.ks".into());

        assert!(left.is_assignable_to(&same, &parents));
        assert!(!left.is_assignable_to(&other, &parents));
    }
}
