use std::collections::HashMap;

use crate::{
    error::runtime_error::RuntimeError, runtime::object::Object,
    runtime::value::Value,
};

/// Copie un instantané des entrées avant `update`/`copy`, avec réservation
/// explicite afin que les erreurs de capacité récupérables remontent au runtime.
fn clone_dict_entries(
    entries: &[(Value, Value)],
    operation: &str,
) -> Result<Vec<(Value, Value)>, RuntimeError> {
    let mut snapshot = Vec::new();
    snapshot.try_reserve_exact(entries.len()).map_err(|_| {
        RuntimeError::FormatError(format!("mémoire insuffisante pour {operation}"))
    })?;
    snapshot.extend_from_slice(entries);
    Ok(snapshot)
}

// ============================================================
//                         DICT()
// ============================================================

pub fn native_dict(args: &[Value]) -> Result<Value, RuntimeError> {
    if !args.is_empty() {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 0,
            found: args.len(),
        });
    }

    Value::try_new_dict(Vec::new())
}

// ============================================================
//                         GET
// ============================================================

pub fn native_dict_get(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    args[0].dict_get(&args[1])
}

// ============================================================
//                         SET
// ============================================================

pub fn native_dict_set(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 3 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 3,
            found: args.len(),
        });
    }

    args[0].dict_set(&args[1], args[2].clone())?;

    Ok(Value::None)
}

// ============================================================
//                       CONTAINS
// ============================================================

pub fn native_dict_contains(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    Ok(Value::Boolean(args[0].dict_contains(&args[1])?))
}

// ============================================================
//                        REMOVE
// ============================================================

pub fn native_dict_remove(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    args[0].dict_remove(&args[1])
}

// ============================================================
//                          SIZE
// ============================================================

pub fn native_dict_is_empty(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    Ok(Value::Boolean(args[0].dict_len()? == 0))
}

pub fn native_dict_size(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    Ok(Value::Integer(args[0].dict_len()? as i64))
}

// ============================================================
//                          KEYS
// ============================================================

pub fn native_dict_keys(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    args[0].dict_keys()
}

// ============================================================
//                         VALUES
// ============================================================

pub fn native_dict_values(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    args[0].dict_values()
}

// ============================================================
//                         ENTRIES
// ============================================================

pub fn native_dict_entries(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    args[0].dict_items()
}

// ============================================================
//                          CLEAR
// ============================================================

pub fn native_dict_clear(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    args[0].dict_clear()?;

    Ok(Value::None)
}

// ============================================================
//                         GET_OR
// ============================================================

pub fn native_dict_get_or(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 3 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 3,
            found: args.len(),
        });
    }

    if args[0].dict_contains(&args[1])? {
        args[0].dict_get(&args[1])
    } else {
        Ok(args[2].clone())
    }
}

// ============================================================
//                          UPDATE
// ============================================================

pub fn native_dict_update(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }

    let entries = match &args[1] {
        Value::Object(handle) => {
            let object = handle.borrow();

            match &*object {
                Object::Dict(entries) => clone_dict_entries(entries, "Dict.update()")?,
                _ => return Err(RuntimeError::TypeError),
            }
        }

        _ => return Err(RuntimeError::TypeError),
    };

    for (key, value) in entries {
        args[0].dict_set(&key, value)?;
    }

    Ok(Value::None)
}

// ============================================================
//                           COPY
// ============================================================

pub fn native_dict_copy(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    let entries = match &args[0] {
        Value::Object(handle) => {
            let object = handle.borrow();

            match &*object {
                Object::Dict(entries) => clone_dict_entries(entries, "Dict.copy()")?,
                _ => return Err(RuntimeError::TypeError),
            }
        }

        _ => return Err(RuntimeError::TypeError),
    };

    Value::try_new_dict(entries)
}

// ============================================================
//                      METHOD DISPATCH
// ============================================================

pub fn dispatch_method(name: &str, args: &[Value]) -> Result<Option<Value>, RuntimeError> {
    match name {
        // API standard des collections.
        "size" => Ok(Some(native_dict_size(args)?)),
        "is_empty" => Ok(Some(native_dict_is_empty(args)?)),
        // Pour un dict, `contains` teste l'existence d'une CLÉ.
        "contains" => Ok(Some(native_dict_contains(args)?)),
        "entries" => Ok(Some(native_dict_entries(args)?)),
        "to_string" => Ok(Some(super::to_string_method(args)?)),

        // Noms supprimés.
        "length" => Err(super::renamed_method_error("length", "size()")),
        "has" => Err(super::renamed_method_error("has", "contains(key)")),
        "items" => Err(super::renamed_method_error("items", "entries()")),

        "get" => Ok(Some(native_dict_get(args)?)),
        "set" => Ok(Some(native_dict_set(args)?)),
        "remove" => Ok(Some(native_dict_remove(args)?)),
        "keys" => Ok(Some(native_dict_keys(args)?)),
        "values" => Ok(Some(native_dict_values(args)?)),
        "clear" => Ok(Some(native_dict_clear(args)?)),
        "get_or" => Ok(Some(native_dict_get_or(args)?)),
        "update" => Ok(Some(native_dict_update(args)?)),
        "copy" => Ok(Some(native_dict_copy(args)?)),
        _ => Ok(None),
    }
}

pub fn register(globals: &mut HashMap<String, Value>) {
    globals.insert("dict".to_string(), Value::NativeFunction(native_dict));
}



#[cfg(test)]
mod snapshot_tests {
    use super::*;

    #[test]
    fn dict_snapshot_preserves_insertion_order_and_values() {
        let source = vec![
            (Value::Integer(1), Value::Integer(10)),
            (Value::Integer(2), Value::Integer(20)),
        ];
        let snapshot = clone_dict_entries(&source, "test").unwrap();
        assert_eq!(snapshot, source);
    }
}
