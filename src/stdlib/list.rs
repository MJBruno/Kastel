use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;

use crate::{
    error::runtime_error::RuntimeError, runtime::gc_handle::Gc, runtime::object::Object,
    runtime::value::Value,
};

/// Taille maximale (en octets) produite par `List.join()`.
/// Gardée cohérente avec les limites des opérations sur les chaînes.
const MAX_JOIN_BYTES: usize = 256 * 1024 * 1024;

fn append_join_fragment(
    output: &mut String,
    fragment: &str,
    limit: usize,
) -> Result<(), RuntimeError> {
    let new_len = output
        .len()
        .checked_add(fragment.len())
        .filter(|length| *length <= limit)
        .ok_or_else(|| {
            RuntimeError::FormatError("résultat trop grand pour List.join()".to_string())
        })?;

    output.try_reserve(new_len - output.len()).map_err(|_| {
        RuntimeError::FormatError("mémoire insuffisante pour List.join()".to_string())
    })?;
    output.push_str(fragment);
    Ok(())
}

/// Écrit directement l'affichage dans un tampon borné. Contrairement à
/// `value.to_string()`, cette approche ne construit pas d'abord une copie
/// potentiellement énorme avant de vérifier sa taille.
struct BoundedJoinWriter<'a> {
    output: &'a mut String,
    limit: usize,
    failed: bool,
}

impl fmt::Write for BoundedJoinWriter<'_> {
    fn write_str(&mut self, fragment: &str) -> fmt::Result {
        if self.failed {
            return Err(fmt::Error);
        }

        let Some(new_len) = self
            .output
            .len()
            .checked_add(fragment.len())
            .filter(|length| *length <= self.limit)
        else {
            self.failed = true;
            return Err(fmt::Error);
        };

        if self
            .output
            .try_reserve(new_len - self.output.len())
            .is_err()
        {
            self.failed = true;
            return Err(fmt::Error);
        }

        self.output.push_str(fragment);
        Ok(())
    }
}

fn append_join_value(output: &mut String, value: &Value, limit: usize) -> Result<(), RuntimeError> {
    let mut writer = BoundedJoinWriter {
        output,
        limit,
        failed: false,
    };
    let result = fmt::write(&mut writer, format_args!("{value}"));

    if writer.failed || result.is_err() {
        return Err(RuntimeError::FormatError(
            "résultat trop grand ou mémoire insuffisante pour List.join()".to_string(),
        ));
    }

    Ok(())
}

fn expect_index(value: &Value) -> Result<usize, RuntimeError> {
    match value {
        Value::Integer(index) if *index >= 0 => {
            usize::try_from(*index).map_err(|_| RuntimeError::TypeError)
        }

        Value::Float(index)
            if index.is_finite()
                && *index >= 0.0
                && index.fract() == 0.0
                && *index <= usize::MAX as f64 =>
        {
            Ok(*index as usize)
        }

        _ => Err(RuntimeError::ArrayIndexNotInteger),
    }
}

fn expect_slice_index(value: &Value, length: usize) -> Result<isize, RuntimeError> {
    let raw = match value {
        Value::Integer(value) => isize::try_from(*value).map_err(|_| RuntimeError::TypeError)?,

        Value::Float(value)
            if value.is_finite()
                && value.fract() == 0.0
                && *value >= isize::MIN as f64
                && *value <= isize::MAX as f64 =>
        {
            *value as isize
        }

        _ => return Err(RuntimeError::ArrayIndexNotInteger),
    };

    let len = length as isize;

    if raw < 0 {
        Ok((len + raw).max(0))
    } else {
        Ok(raw.min(len))
    }
}

fn with_array<R>(
    value: &Value,
    callback: impl FnOnce(&Vec<Value>) -> Result<R, RuntimeError>,
) -> Result<R, RuntimeError> {
    match value {
        Value::Object(handle) => {
            let object = handle.borrow();

            match &*object {
                Object::List(array) => callback(array),
                _ => Err(RuntimeError::TypeError),
            }
        }

        _ => Err(RuntimeError::TypeError),
    }
}

fn with_array_mut<R>(
    value: &Value,
    callback: impl FnOnce(&mut Vec<Value>) -> Result<R, RuntimeError>,
) -> Result<R, RuntimeError> {
    match value {
        Value::Object(handle) => {
            let mut object = handle.borrow_mut();

            match &mut *object {
                Object::List(array) => callback(array),
                _ => Err(RuntimeError::TypeError),
            }
        }

        _ => Err(RuntimeError::TypeError),
    }
}

/// Réserve la capacité avant toute croissance d'une liste. Cela transforme
/// les erreurs de capacité/allocation récupérables en erreur du runtime au
/// lieu de laisser `push`/`insert` tenter une allocation implicite.
fn reserve_list_growth(array: &mut Vec<Value>, additional: usize) -> Result<(), RuntimeError> {
    array
        .try_reserve(additional)
        .map_err(|_| RuntimeError::FormatError("mémoire insuffisante pour List".to_string()))
}

/// Copie une tranche après avoir réservé explicitement sa capacité.
fn try_copy_values(values: &[Value]) -> Result<Vec<Value>, RuntimeError> {
    let mut copy = Vec::new();
    copy.try_reserve_exact(values.len()).map_err(|_| {
        RuntimeError::FormatError("mémoire insuffisante pour copier List".to_string())
    })?;
    copy.extend_from_slice(values);
    Ok(copy)
}
#[allow(dead_code)]
pub fn native_dict_compat_array_placeholder(_args: &[Value]) -> Result<Value, RuntimeError> {
    Err(RuntimeError::NativeError)
}

// ============================================================
//                      LIST METHODS
// ============================================================
pub fn native_size(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    Ok(Value::Integer(with_array(&args[0], |array| {
        Ok(array.len() as i64)
    })?))
}

pub fn native_is_empty(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    Ok(Value::Boolean(with_array(&args[0], |array| {
        Ok(array.is_empty())
    })?))
}

/// `add(value)` : ajoute en fin de tableau. Renvoie toujours `true`
/// (même signature que `Set.add`, qui renvoie `false` pour un doublon).
pub fn native_add(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    with_array_mut(&args[0], |array| {
        reserve_list_growth(array, 1)?;
        array.push(args[1].clone());
        Ok(())
    })?;

    Ok(Value::Boolean(true))
}

pub fn native_pop(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    with_array_mut(&args[0], |array| Ok(array.pop().unwrap_or(Value::None)))
}

pub fn native_insert(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 3 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 3,
            found: args.len(),
        });
    }

    let index = expect_index(&args[1])?;

    let length = with_array_mut(&args[0], |array| {
        if index > array.len() {
            return Err(RuntimeError::ArrayIndexOutOfBounds {
                index,
                length: array.len(),
            });
        }

        reserve_list_growth(array, 1)?;
        array.insert(index, args[2].clone());

        Ok(array.len())
    })?;

    Ok(Value::Integer(length as i64))
}

/// `remove(value)` : retire la PREMIÈRE occurrence de `value`. Renvoie
/// `true` si elle était présente (jamais d'erreur pour une valeur absente),
/// comme `Set.remove`. Pour retirer par POSITION : `remove_at(index)`.
pub fn native_remove(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    let position = with_array(&args[0], |array| {
        Ok(array
            .iter()
            .position(|element| Value::equals(element.clone(), args[1].clone())))
    })?;

    match position {
        Some(index) => with_array_mut(&args[0], |array| {
            array.remove(index);
            Ok(Value::Boolean(true))
        }),

        None => Ok(Value::Boolean(false)),
    }
}

/// `remove_at(index)` : retire l'élément à la position `index` et le
/// renvoie (ancien comportement de `remove(index)`).
pub fn native_remove_at(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    let index = expect_index(&args[1])?;

    with_array_mut(&args[0], |array| {
        if index >= array.len() {
            return Err(RuntimeError::ArrayIndexOutOfBounds {
                index,
                length: array.len(),
            });
        }

        Ok(array.remove(index))
    })
}

pub fn native_get(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    let index = expect_index(&args[1])?;

    with_array(&args[0], |array| {
        array
            .get(index)
            .cloned()
            .ok_or(RuntimeError::ArrayIndexOutOfBounds {
                index,
                length: array.len(),
            })
    })
}

pub fn native_set(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 3 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 3,
            found: args.len(),
        });
    }

    let index = expect_index(&args[1])?;

    with_array_mut(&args[0], |array| {
        if index >= array.len() {
            return Err(RuntimeError::ArrayIndexOutOfBounds {
                index,
                length: array.len(),
            });
        }

        array[index] = args[2].clone();

        Ok(Value::None)
    })
}

pub fn native_contains(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    with_array(&args[0], |array| {
        Ok(Value::Boolean(array.iter().any(|value| {
            Value::equals(value.clone(), args[1].clone())
        })))
    })
}

pub fn native_index_of(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    with_array(&args[0], |array| {
        let index = array
            .iter()
            .position(|value| Value::equals(value.clone(), args[1].clone()))
            .map(|index| index as i64)
            .unwrap_or(-1);

        Ok(Value::Integer(index))
    })
}

pub fn native_slice(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 3 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 3,
            found: args.len(),
        });
    }

    with_array(&args[0], |array| {
        let start = expect_slice_index(&args[1], array.len())?;

        let end = expect_slice_index(&args[2], array.len())?;

        let start = start as usize;
        let end = end as usize;

        if start >= end {
            return Ok(Value::new_array(Vec::new()));
        }

        Ok(Value::new_array(try_copy_values(&array[start..end])?))
    })
}

pub fn native_reverse(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    with_array_mut(&args[0], |array| {
        array.reverse();
        Ok(args[0].clone())
    })
}

pub fn native_join(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    let separator = args[1].as_string_value().ok_or(RuntimeError::TypeError)?;

    with_array(&args[0], |array| {
        let mut output = String::new();

        for (index, value) in array.iter().enumerate() {
            if index != 0 {
                append_join_fragment(&mut output, &separator, MAX_JOIN_BYTES)?;
            }

            append_join_value(&mut output, value, MAX_JOIN_BYTES)?;
        }

        Ok(Value::new_string(output))
    })
}

pub fn native_clear(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    with_array_mut(&args[0], |array| {
        array.clear();
        Ok(Value::None)
    })
}

pub fn native_first(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    with_array(&args[0], |array| {
        Ok(array.first().cloned().unwrap_or(Value::None))
    })
}

pub fn native_last(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    with_array(&args[0], |array| {
        Ok(array.last().cloned().unwrap_or(Value::None))
    })
}

pub fn native_sort(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    let Value::Object(array_handle) = &args[0] else {
        return Err(RuntimeError::TypeError);
    };

    with_array_mut(&args[0], |array| {
        sort_values(array, array_handle)?;
        Ok(args[0].clone())
    })
}

/// Famille de valeurs triables : on ne trie que des nombres entre eux, des
/// chaînes entre elles ou des booléens entre eux.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKind {
    Number,
    Text,
    Boolean,
}

fn sort_kind(value: &Value, array_handle: &Gc<Object>) -> Option<SortKind> {
    match value {
        Value::Integer(_) | Value::Float(_) => Some(SortKind::Number),

        Value::Boolean(_) => Some(SortKind::Boolean),

        Value::Object(handle) => {
            // Le tableau est déjà emprunté en écriture par l'appelant : un
            // tableau qui se contient lui-même ne doit pas être ré-emprunté
            // (panique `already mutably borrowed`).
            if Gc::<Object>::ptr_eq(handle, array_handle) {
                return None;
            }

            match &*handle.borrow() {
                Object::String(_) => Some(SortKind::Text),
                _ => None,
            }
        }

        _ => None,
    }
}

/// Tri en place. Avant ce correctif, `compare_values` renvoyait `Equal` pour
/// toute paire non comparable (types mélangés, objets, NaN) : le tri était
/// alors un no-op SILENCIEUX, et la relation obtenue n'étant pas un ordre
/// total, `sort_by` peut même paniquer (Rust >= 1.81). Désormais :
///   - une liste hétérogène ou non triable lève `TypeError` ;
///   - les nombres suivent un ordre total (comparaison Integer/Float exacte,
///     NaN placé en dernier).
fn sort_values(array: &mut [Value], array_handle: &Gc<Object>) -> Result<(), RuntimeError> {
    if array.len() < 2 {
        return Ok(());
    }

    let Some(kind) = sort_kind(&array[0], array_handle) else {
        return Err(RuntimeError::TypeError);
    };

    for value in array.iter() {
        if sort_kind(value, array_handle) != Some(kind) {
            return Err(RuntimeError::TypeError);
        }
    }

    match kind {
        SortKind::Number => array.sort_by(compare_numbers),
        SortKind::Boolean => array.sort_by(compare_booleans),
        SortKind::Text => array.sort_by(compare_texts),
    }

    Ok(())
}

fn compare_floats(a: f64, b: f64) -> Ordering {
    match a.partial_cmp(&b) {
        Some(ordering) => ordering,
        // Au moins un NaN : NaN est « plus grand » que tout, et égal à NaN.
        None => a.is_nan().cmp(&b.is_nan()),
    }
}

fn compare_numbers(left: &Value, right: &Value) -> Ordering {
    match (left, right) {
        (Value::Integer(a), Value::Integer(b)) => a.cmp(b),

        (Value::Float(a), Value::Float(b)) => compare_floats(*a, *b),

        (Value::Integer(a), Value::Float(b)) => {
            Value::compare_integer_float(*a, *b).unwrap_or(Ordering::Less)
        }

        (Value::Float(a), Value::Integer(b)) => Value::compare_integer_float(*b, *a)
            .map(Ordering::reverse)
            .unwrap_or(Ordering::Greater),

        _ => Ordering::Equal,
    }
}

fn compare_booleans(left: &Value, right: &Value) -> Ordering {
    match (left, right) {
        (Value::Boolean(a), Value::Boolean(b)) => a.cmp(b),
        _ => Ordering::Equal,
    }
}

fn compare_texts(left: &Value, right: &Value) -> Ordering {
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => match (&*a.borrow(), &*b.borrow()) {
            (Object::String(a), Object::String(b)) => a.cmp(b),
            _ => Ordering::Equal,
        },
        _ => Ordering::Equal,
    }
}

/// Convertit une liste d’octets non signés en `Bytes` immuable.
/// Chaque élément doit être un entier de 0 à 255.
fn native_to_bytes(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    with_array(&args[0], |array| {
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(array.len())
            .map_err(|_| RuntimeError::AllocationFailed {
                operation: "List.to_bytes",
            })?;

        for (index, value) in array.iter().enumerate() {
            match value {
                Value::Integer(byte) if (0..=255).contains(byte) => bytes.push(*byte as u8),
                _ => {
                    return Err(RuntimeError::FormatError(format!(
                        "List.to_bytes(): l’élément {index} doit être un entier compris entre 0 et 255"
                    )));
                }
            }
        }

        Ok(Value::new_bytes(bytes))
    })
}

pub fn native_copy(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    with_array(&args[0], |array| {
        Ok(Value::new_array(try_copy_values(array)?))
    })
}

// ============================================================
//                     METHOD DISPATCH
// ============================================================

pub fn dispatch_method(name: &str, args: &[Value]) -> Result<Option<Value>, RuntimeError> {
    let result = match name {
        // API standard des collections.
        "size" => Some(native_size(args)?),
        "is_empty" => Some(native_is_empty(args)?),
        "add" => Some(native_add(args)?),
        "remove" => Some(native_remove(args)?),
        "remove_at" => Some(native_remove_at(args)?),
        "to_string" => Some(super::to_string_method(args)?),

        // Noms supprimés.
        "length" => return Err(super::renamed_method_error("length", "size()")),
        "push" => return Err(super::renamed_method_error("push", "add(value)")),

        "pop" => Some(native_pop(args)?),
        "insert" => Some(native_insert(args)?),
        "get" => Some(native_get(args)?),
        "set" => Some(native_set(args)?),
        "contains" => Some(native_contains(args)?),
        "index_of" => Some(native_index_of(args)?),
        "slice" => Some(native_slice(args)?),
        "reverse" => Some(native_reverse(args)?),
        "join" => Some(native_join(args)?),
        "clear" => Some(native_clear(args)?),
        "first" => Some(native_first(args)?),
        "last" => Some(native_last(args)?),
        "sort" => Some(native_sort(args)?),
        "copy" => Some(native_copy(args)?),
        "to_bytes" => Some(native_to_bytes(args)?),

        // Ces méthodes sont exécutées directement par la VM.
        "map" | "filter" | "reduce" | "any" | "all" => None,

        _ => return Ok(None),
    };

    Ok(result)
}

// Les anciennes natives globales ne sont plus exposées.
// Les listes sont manipulées par leur API objet.

pub fn register(globals: &mut HashMap<String, Value>) {
    let _ = globals;
}

#[cfg(test)]
mod bytes_conversion_tests {
    use super::native_to_bytes;
    use crate::{
        error::runtime_error::RuntimeError,
        runtime::{object::Object, value::Value},
        stdlib::bytes,
    };

    #[test]
    fn list_to_bytes_accepts_unsigned_octets_and_preserves_invalid_utf8_for_validation() {
        let list = Value::new_array(vec![Value::Integer(0xC3), Value::Integer(0xA9)]);
        let encoded = native_to_bytes(&[list]).unwrap();
        assert!(matches!(
            &encoded,
            Value::Object(handle)
                if matches!(&*handle.borrow(), Object::Bytes(b) if b == &[0xC3, 0xA9])
        ));
        assert_eq!(
            bytes::dispatch_method("to_utf8", &[encoded])
                .unwrap()
                .unwrap()
                .as_string_value()
                .as_deref(),
            Some("é")
        );
    }

    #[test]
    fn list_to_bytes_rejects_values_outside_the_octet_range() {
        for value in [
            Value::Integer(-1),
            Value::Integer(256),
            Value::Boolean(true),
            Value::new_string("1".into()),
        ] {
            let list = Value::new_array(vec![value]);
            assert!(matches!(
                native_to_bytes(&[list]),
                Err(RuntimeError::FormatError(message)) if message.contains("0 et 255")
            ));
        }
    }
}

#[cfg(test)]
mod sort_tests {
    use super::native_sort;
    use crate::runtime::object::Object;
    use crate::runtime::value::Value;

    fn ints(values: &[i64]) -> Value {
        Value::new_array(values.iter().map(|v| Value::Integer(*v)).collect())
    }

    fn contents(array: &Value) -> Vec<Value> {
        match array {
            Value::Object(handle) => match &*handle.borrow() {
                Object::List(items) => items.clone(),
                _ => panic!("tableau attendu"),
            },
            _ => panic!("tableau attendu"),
        }
    }

    #[test]
    fn sorts_integers() {
        let array = ints(&[3, 1, 2]);
        native_sort(std::slice::from_ref(&array)).unwrap();
        let sorted: Vec<i64> = contents(&array)
            .into_iter()
            .map(|v| match v {
                Value::Integer(i) => i,
                _ => panic!(),
            })
            .collect();
        assert_eq!(sorted, vec![1, 2, 3]);
    }

    #[test]
    fn mixed_types_are_a_type_error_not_a_silent_noop() {
        let array = Value::new_array(vec![Value::Integer(1), Value::new_string("a".to_string())]);
        assert!(native_sort(&[array]).is_err());
    }

    #[test]
    fn non_sortable_objects_are_a_type_error() {
        let a = Value::new_array(vec![]);
        let b = Value::new_array(vec![]);
        assert!(native_sort(&[Value::new_array(vec![a, b])]).is_err());
    }

    #[test]
    fn nan_does_not_panic_and_sorts_last() {
        let array = Value::new_array(vec![
            Value::Float(f64::NAN),
            Value::Integer(2),
            Value::Float(1.5),
            Value::Float(f64::NAN),
            Value::Integer(1),
        ]);
        native_sort(std::slice::from_ref(&array)).unwrap();
        let items = contents(&array);
        assert!(matches!(items[0], Value::Integer(1)));
        assert!(matches!(items[1], Value::Float(f) if f == 1.5));
        assert!(matches!(items[2], Value::Integer(2)));
        assert!(matches!(items[3], Value::Float(f) if f.is_nan()));
        assert!(matches!(items[4], Value::Float(f) if f.is_nan()));
    }

    #[test]
    fn array_containing_itself_is_rejected_without_panicking() {
        let array = Value::new_array(vec![Value::Integer(1)]);
        if let Value::Object(handle) = &array
            && let Object::List(items) = &mut *handle.borrow_mut()
        {
            items.push(array.clone());
        }
        assert!(native_sort(&[array]).is_err());
    }
}

#[cfg(test)]
mod join_bounds_tests {
    use super::{append_join_fragment, append_join_value, native_join};
    use crate::runtime::value::Value;

    #[test]
    fn join_rejects_output_over_limit_before_appending_fragment() {
        let mut output = String::from("ab");
        let error = append_join_fragment(&mut output, "cd", 3).unwrap_err();
        assert!(format!("{error}").contains("trop grand"));
        assert_eq!(output, "ab");
    }

    #[test]
    fn join_bounds_formatted_values_during_rendering() {
        let mut output = String::new();
        let value = Value::new_string("abcdef".to_string());
        let error = append_join_value(&mut output, &value, 3).unwrap_err();
        assert!(format!("{error}").contains("List.join"));
        assert!(output.is_empty());
    }

    #[test]
    fn list_join_keeps_normal_separator_and_value_semantics() {
        let values = Value::new_array(vec![
            Value::new_string("a".to_string()),
            Value::Integer(2),
            Value::Boolean(true),
        ]);
        let result = native_join(&[values, Value::new_string("-".to_string())]).unwrap();
        assert_eq!(result.as_string_value().as_deref(), Some("a-2-true"));
    }
}

#[cfg(test)]
mod list_allocation_tests {
    use super::{reserve_list_growth, try_copy_values};
    use crate::runtime::value::Value;

    #[test]
    fn list_growth_reservation_rejects_capacity_overflow_without_mutation() {
        let mut values = vec![Value::Integer(7)];
        let error = reserve_list_growth(&mut values, usize::MAX).unwrap_err();

        assert!(format!("{error}").contains("mémoire insuffisante"));
        assert_eq!(values.len(), 1);
        assert!(matches!(values[0], Value::Integer(7)));
    }

    #[test]
    fn fallible_list_copy_preserves_order_and_values() {
        let values = vec![
            Value::Integer(1),
            Value::new_string("kastel".to_string()),
            Value::Boolean(true),
        ];
        let copied = try_copy_values(&values).unwrap();

        assert_eq!(copied.len(), 3);
        assert!(matches!(copied[0], Value::Integer(1)));
        assert_eq!(copied[1].as_string_value().as_deref(), Some("kastel"));
        assert!(matches!(copied[2], Value::Boolean(true)));
    }
}
