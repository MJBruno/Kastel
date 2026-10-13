// ================================================================
// ITERATOR
// ================================================================
//
// Un Iterator Kastel est toujours un Object::Iterator.
//
// Sources natives :
//   - Range
//   - Array
//
// Adaptateurs paresseux :
//   - Map
//   - Filter
//   - Take
//   - Skip
//
// `cached` est utilisé par has_next()/peek() pour regarder l'élément
// suivant sans le perdre.
//
// Les callbacks sont exécutés par la VM, car eux seuls ont accès à
// invoke_sync().
// ================================================================

use crate::error::runtime_error::RuntimeError;
use crate::runtime::gc_handle::Gc;
use crate::runtime::object::Object;
use crate::runtime::value::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum IteratorKind {
    Range {
        current: f64,
        stop: f64,
        step: f64,
    },

    Array {
        array: Gc<Object>,
        index: usize,
    },

    Dict {
        dict: Gc<Object>,
        index: usize,
    },

    String {
        string: Gc<Object>,
        index: usize,
    },

    Map {
        source: Box<Value>,
        callback: Value,
    },

    Filter {
        source: Box<Value>,
        callback: Value,
    },

    Take {
        source: Box<Value>,
        remaining: usize,
    },

    Skip {
        source: Box<Value>,
        remaining: usize,
    },

    /// Instance Kastel implémentant `Iterator<T>`.
    User {
        object: Value,
    },
}
#[derive(Debug, Clone, PartialEq)]
pub struct IteratorState {
    pub(crate) kind: IteratorKind,

    // Élément récupéré par peek()/has_next(), mais pas encore consommé.
    pub(crate) cached: Option<Value>,
}

impl IteratorState {
    pub(crate) fn new(kind: IteratorKind) -> Self {
        Self { kind, cached: None }
    }

    /// Réinitialisation utilisée par le GC pour casser les cycles.
    pub(crate) fn reset_for_gc(&mut self) {
        self.kind = IteratorKind::Range {
            current: 0.0,
            stop: 0.0,
            step: 1.0,
        };

        self.cached = None;
    }

    /// Donne toutes les Value retenues par l'itérateur au GC.
    pub(crate) fn visit_values<F>(&self, mut visit: F)
    where
        F: FnMut(&Value),
    {
        if let Some(cached) = &self.cached {
            visit(cached);
        }

        match &self.kind {
            IteratorKind::Range { .. } => {}

            IteratorKind::Array { array, .. } => {
                let value = Value::Object(array.clone());
                visit(&value);
            }

            IteratorKind::Dict { dict, .. } => {
                let value = Value::Object(dict.clone());
                visit(&value);
            }

            IteratorKind::String { string, .. } => {
                let value = Value::Object(string.clone());
                visit(&value);
            }
            IteratorKind::Map { source, callback } => {
                visit(source);
                visit(callback);
            }

            IteratorKind::Filter { source, callback } => {
                visit(source);
                visit(callback);
            }

            IteratorKind::Take { source, .. } => {
                visit(source);
            }

            IteratorKind::Skip { source, .. } => {
                visit(source);
            }

            IteratorKind::User { object } => {
                visit(object);
            }
        }
    }
}

impl Value {
    // ============================================================
    //                      CONSTRUCTION
    // ============================================================

    /// Range léger et réutilisable.
    pub fn new_range(start: f64, stop: f64, step: f64) -> Self {
        Self::new_range_iterator(start, stop, step)
    }

    fn new_iterator(state: IteratorState) -> Value {
        let handle = Gc::new(Object::Iterator(state));

        crate::runtime::gc::register_object(&handle);

        Value::Object(handle)
    }

    fn new_range_iterator(start: f64, stop: f64, step: f64) -> Value {
        Self::new_iterator(IteratorState::new(IteratorKind::Range {
            current: start,
            stop,
            step,
        }))
    }

    fn new_array_iterator(array: Gc<Object>) -> Value {
        Self::new_iterator(IteratorState::new(IteratorKind::Array { array, index: 0 }))
    }

    // ============================================================
    //                 LAZY ITERATOR CONSTRUCTORS
    // ============================================================

    pub(crate) fn new_map_iterator(source: Value, callback: Value) -> Value {
        Self::new_iterator(IteratorState::new(IteratorKind::Map {
            source: Box::new(source),
            callback,
        }))
    }

    pub(crate) fn new_filter_iterator(source: Value, callback: Value) -> Value {
        Self::new_iterator(IteratorState::new(IteratorKind::Filter {
            source: Box::new(source),
            callback,
        }))
    }

    pub(crate) fn new_take_iterator(source: Value, remaining: usize) -> Value {
        Self::new_iterator(IteratorState::new(IteratorKind::Take {
            source: Box::new(source),
            remaining,
        }))
    }

    pub(crate) fn new_skip_iterator(source: Value, remaining: usize) -> Value {
        Self::new_iterator(IteratorState::new(IteratorKind::Skip {
            source: Box::new(source),
            remaining,
        }))
    }

    pub(crate) fn new_user_iterator(object: Value) -> Value {
        Self::new_iterator(IteratorState::new(IteratorKind::User { object }))
    }

    // ============================================================
    //                      TO ITERATOR
    // ============================================================

    /// Convertit une valeur en itérateur à état.
    ///
    /// Range  -> nouvel itérateur
    /// Array  -> nouvel itérateur
    /// Iterator -> lui-même
    pub fn to_iterator(&self) -> Result<Value, RuntimeError> {
        match self {
            // ========================================================
            // RANGE
            // ========================================================
            Value::Range { start, stop, step } => {
                Ok(Value::new_range_iterator(*start, *stop, *step))
            }

            // ========================================================
            // OBJECT
            // ========================================================
            Value::Object(handle) => {
                match &*handle.borrow() {
                    // -----------------------------------------------
                    // ITERATOR
                    // -----------------------------------------------
                    Object::Iterator(_) => Ok(self.clone()),

                    // -----------------------------------------------
                    // ARRAY / TUPLE
                    //
                    // Un tuple s'itère exactement comme un array (même
                    // représentation `Vec<Value>` en lecture) : on
                    // réutilise donc le même IteratorKind::Array.
                    // -----------------------------------------------
                    Object::List(_) | Object::Tuple(_) | Object::Set(_) => {
                        Ok(Value::new_array_iterator(handle.clone()))
                    }

                    // -----------------------------------------------
                    // DICT
                    // -----------------------------------------------
                    Object::Dict(_) => Ok(Value::new_dict_iterator(handle.clone())),

                    // -----------------------------------------------
                    // STRING
                    // -----------------------------------------------
                    Object::String(_) => Ok(Value::new_string_iterator(handle.clone())),

                    // -----------------------------------------------
                    // USER ITERATOR
                    // -----------------------------------------------
                    Object::Instance { class, .. } => {
                        let class = class.clone().ok_or(RuntimeError::TypeError)?;
                        let class_object = class.borrow();

                        let Object::Class { methods, .. } = &*class_object else {
                            return Err(RuntimeError::TypeError);
                        };

                        if methods.contains_key("next") && methods.contains_key("has_next") {
                            Ok(Value::new_user_iterator(self.clone()))
                        } else {
                            Err(RuntimeError::NotIterable)
                        }
                    }

                    _ => Err(RuntimeError::NotIterable),
                }
            }

            _ => Err(RuntimeError::NotIterable),
        }
    }
    fn new_dict_iterator(dict: Gc<Object>) -> Value {
        Self::new_iterator(IteratorState::new(IteratorKind::Dict { dict, index: 0 }))
    }

    fn new_string_iterator(string: Gc<Object>) -> Value {
        Self::new_iterator(IteratorState::new(IteratorKind::String {
            string,
            index: 0,
        }))
    }

    // ============================================================
    //             LEGACY LOW-LEVEL ITERATOR API
    // ============================================================
    //
    // Ces deux méthodes restent pour les utilisateurs internes
    // existants. Les iterators fonctionnels sont exécutés par la VM.
    //
    // ============================================================

    pub fn iterator_has_next(&self) -> Result<bool, RuntimeError> {
        let Value::Object(handle) = self else {
            return Err(RuntimeError::TypeError);
        };

        let object = handle.borrow();

        let Object::Iterator(state) = &*object else {
            return Err(RuntimeError::TypeError);
        };

        if state.cached.is_some() {
            return Ok(true);
        }

        match &state.kind {
            IteratorKind::Range {
                current,
                stop,
                step,
            } => {
                if *step >= 0.0 {
                    Ok(current < stop)
                } else {
                    Ok(current > stop)
                }
            }
            IteratorKind::Dict { dict, index } => {
                let dict = dict.borrow();

                let Object::Dict(entries) = &*dict else {
                    return Err(RuntimeError::TypeError);
                };

                Ok(*index < entries.len())
            }

            IteratorKind::String { string, index } => {
                let string = string.borrow();

                let Object::String(value) = &*string else {
                    return Err(RuntimeError::TypeError);
                };

                Ok(*index < value.chars().count())
            }
            IteratorKind::Array { array, index } => {
                let array = array.borrow();

                let length = match &*array {
                    Object::List(elements) | Object::Tuple(elements) => elements.len(),
                    Object::Set(elements) => elements.len(),
                    _ => return Err(RuntimeError::TypeError),
                };

                Ok(*index < length)
            }

            // Les adaptateurs avec callback doivent passer par la VM.
            IteratorKind::Map { .. }
            | IteratorKind::Filter { .. }
            | IteratorKind::Take { .. }
            | IteratorKind::Skip { .. }
            | IteratorKind::User { .. } => Err(RuntimeError::TypeError),
        }
    }
    // pub fn is_iterable(value: &Value) -> bool {
    //     match value {
    //         Value::Range { .. } => true,

    //         Value::Object(handle) => {
    //             matches!(
    //                 &*handle.borrow(),
    //                 Object::List(_) | Object::Dict(_) | Object::String(_) | Object::Iterator(_)
    //             )
    //         }

    //         _ => false,
    //     }
    // }
    pub fn iterator_next(&self) -> Result<Value, RuntimeError> {
        let Value::Object(handle) = self else {
            return Err(RuntimeError::TypeError);
        };

        let mut object = handle.borrow_mut();

        let Object::Iterator(state) = &mut *object else {
            return Err(RuntimeError::TypeError);
        };

        if let Some(value) = state.cached.take() {
            return Ok(value);
        }

        match &mut state.kind {
            // ============================================================
            // RANGE
            // ============================================================
            IteratorKind::Range {
                current,
                stop,
                step,
            } => {
                let has_next = if *step >= 0.0 {
                    *current < *stop
                } else {
                    *current > *stop
                };

                if !has_next {
                    return Err(RuntimeError::IteratorExhausted);
                }

                let value = *current;

                *current += *step;

                Ok(Value::Integer(value as i64))
            }

            // ============================================================
            // ARRAY
            // ============================================================
            IteratorKind::Array { array, index } => {
                let array = array.borrow();

                let elements: &[Value] = match &*array {
                    Object::List(elements) | Object::Tuple(elements) => &elements[..],
                    Object::Set(elements) => &elements[..],
                    _ => return Err(RuntimeError::TypeError),
                };

                if *index >= elements.len() {
                    return Err(RuntimeError::IteratorExhausted);
                }

                let value = elements[*index].clone();

                *index += 1;

                Ok(value)
            }

            // ============================================================
            // DICT
            //
            // dict -> iterator des clés
            // ============================================================
            IteratorKind::Dict { dict, index } => {
                let dict = dict.borrow();

                let Object::Dict(entries) = &*dict else {
                    return Err(RuntimeError::TypeError);
                };

                if *index >= entries.len() {
                    return Err(RuntimeError::IteratorExhausted);
                }

                let value = entries[*index].0.clone();

                *index += 1;

                Ok(value)
            }

            // ============================================================
            // STRING
            //
            // string -> iterator des caractères
            // ============================================================
            IteratorKind::String { string, index } => {
                let string = string.borrow();

                let Object::String(value) = &*string else {
                    return Err(RuntimeError::TypeError);
                };

                let character = value
                    .chars()
                    .nth(*index)
                    .ok_or(RuntimeError::IteratorExhausted)?;

                *index += 1;

                Ok(Value::new_string(character.to_string()))
            }

            // ============================================================
            // LAZY ADAPTERS
            //
            // Ces itérateurs nécessitent la VM pour exécuter les callbacks.
            // ============================================================
            IteratorKind::Map { .. }
            | IteratorKind::Filter { .. }
            | IteratorKind::Take { .. }
            | IteratorKind::Skip { .. }
            | IteratorKind::User { .. } => Err(RuntimeError::TypeError),
        }
    }
}

// pub fn iterator_to_array(
//     value: &Value,
//     vm: &mut crate::vm::machine::VirtualMachine,
// ) -> Result<Value, RuntimeError> {
//     let iterator = value.to_iterator()?;

//     let mut values = Vec::new();

//     loop {
//         match vm.iterator_next_value(&iterator) {
//             Ok(value) => values.push(value),

//             Err(RuntimeError::IteratorExhausted) => {
//                 break;
//             }

//             Err(error) => {
//                 return Err(error);
//             }
//         }
//     }

//     Ok(Value::new_array(values))
// }
// ================================================================
//                     MATERIALISATION
// ================================================================

/// Limite commune aux matérialisations d'itérateurs en List.
/// Un range peut être infini en pratique (ou simplement trop grand) : ne pas
/// laisser `list(range(...))` accumuler indéfiniment des valeurs.
pub(crate) const MAX_MATERIALIZED_ITERATOR_ELEMENTS: usize = 1_000_000;

/// Matérialise un itérable simple en tableau.
///
/// Les itérateurs fonctionnels sont exécutés par `iterator.collect()`
/// au niveau VM. Si la limite ou une réservation est refusée, la prochaine
/// valeur n'est pas consommée : l'erreur ne perd pas un élément de plus.
pub fn drain_to_array(value: &Value) -> Result<Value, RuntimeError> {
    drain_to_array_with_limit(value, MAX_MATERIALIZED_ITERATOR_ELEMENTS)
}

fn drain_to_array_with_limit(value: &Value, limit: usize) -> Result<Value, RuntimeError> {
    let iterator = value.to_iterator()?;
    let mut elements = Vec::new();

    while iterator.iterator_has_next()? {
        if elements.len() >= limit {
            return Err(RuntimeError::ResourceLimitExceeded {
                resource: "éléments matérialisés par un itérateur",
                limit,
            });
        }

        elements
            .try_reserve(1)
            .map_err(|_| RuntimeError::AllocationFailed {
                operation: "la matérialisation d'un itérateur",
            })?;
        elements.push(iterator.iterator_next()?);
    }

    Ok(Value::new_array(elements))
}

#[cfg(test)]
mod materialization_tests {
    use super::*;

    #[test]
    fn iterator_materialization_accepts_the_exact_limit() {
        let iterator = Value::new_range(0.0, 3.0, 1.0).to_iterator().unwrap();
        let result = drain_to_array_with_limit(&iterator, 3).unwrap();
        assert_eq!(result.array_len().unwrap(), 3);
    }

    #[test]
    fn iterator_materialization_rejects_over_limit_without_consuming_next_value() {
        let iterator = Value::new_range(0.0, 4.0, 1.0).to_iterator().unwrap();
        let error = drain_to_array_with_limit(&iterator, 3).unwrap_err();
        assert!(matches!(
            error,
            RuntimeError::ResourceLimitExceeded { limit: 3, .. }
        ));
        assert_eq!(iterator.iterator_next().unwrap(), Value::Integer(3));
    }
}
