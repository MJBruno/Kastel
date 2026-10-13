use std::collections::HashMap;

use crate::{
    error::runtime_error::RuntimeError,
    runtime::{object::Object, value::Value},
};

fn with_bytes<R>(
    value: &Value,
    operation: impl FnOnce(&[u8]) -> Result<R, RuntimeError>,
) -> Result<R, RuntimeError> {
    let Value::Object(handle) = value else {
        return Err(RuntimeError::TypeError);
    };
    let object = handle.borrow();
    let Object::Bytes(bytes) = &*object else {
        return Err(RuntimeError::TypeError);
    };
    operation(bytes)
}

fn copy_bytes(value: &Value, operation: &'static str) -> Result<Vec<u8>, RuntimeError> {
    with_bytes(value, |bytes| {
        let mut copy = Vec::new();
        copy.try_reserve_exact(bytes.len())
            .map_err(|_| RuntimeError::AllocationFailed { operation })?;
        copy.extend_from_slice(bytes);
        Ok(copy)
    })
}

fn expect_index(value: &Value) -> Result<usize, RuntimeError> {
    match value {
        Value::Integer(index) if *index >= 0 => {
            usize::try_from(*index).map_err(|_| RuntimeError::IndexOutOfBounds)
        }
        Value::Integer(_) => Err(RuntimeError::IndexOutOfBounds),
        _ => Err(RuntimeError::TypeError),
    }
}

fn native_to_utf8(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    let bytes = copy_bytes(&args[0], "Bytes.to_utf8")?;
    let text = String::from_utf8(bytes).map_err(|error| {
        RuntimeError::FormatError(format!(
            "Bytes.to_utf8(): séquence UTF-8 invalide à l’octet {}",
            error.utf8_error().valid_up_to()
        ))
    })?;
    Ok(Value::new_string(text))
}

fn native_size(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }
    let size = with_bytes(&args[0], |bytes| Ok(bytes.len()))?;
    Ok(Value::Integer(size as i64))
}

fn native_is_empty(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }
    let empty = with_bytes(&args[0], |bytes| Ok(bytes.is_empty()))?;
    Ok(Value::Boolean(empty))
}

fn native_get(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 2 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 2,
            found: args.len(),
        });
    }
    let index = expect_index(&args[1])?;
    let byte = with_bytes(&args[0], |bytes| {
        bytes
            .get(index)
            .copied()
            .ok_or(RuntimeError::IndexOutOfBounds)
    })?;
    Ok(Value::Integer(i64::from(byte)))
}

fn native_to_list(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }
    let bytes = copy_bytes(&args[0], "Bytes.to_list")?;
    let mut values = Vec::new();
    values
        .try_reserve_exact(bytes.len())
        .map_err(|_| RuntimeError::AllocationFailed {
            operation: "Bytes.to_list",
        })?;
    values.extend(
        bytes
            .into_iter()
            .map(|byte| Value::Integer(i64::from(byte))),
    );
    Ok(Value::new_array(values))
}

/// Dispatcher pour les méthodes d'une valeur immuable `Bytes`.
/// Les arguments suivent la convention générale : le récepteur est args[0].
pub fn dispatch_method(name: &str, args: &[Value]) -> Result<Option<Value>, RuntimeError> {
    let result = match name {
        "to_utf8" => Some(native_to_utf8(args)?),
        "size" => Some(native_size(args)?),
        "is_empty" => Some(native_is_empty(args)?),
        "get" | "byte_at" => Some(native_get(args)?),
        "to_list" => Some(native_to_list(args)?),
        "to_string" => {
            if args.len() != 1 {
                return Err(RuntimeError::WrongArgumentCount {
                    expected: 1,
                    found: args.len(),
                });
            }
            Some(Value::new_string(args[0].to_string()))
        }
        _ => return Ok(None),
    };
    Ok(result)
}

/// Enregistre les éventuelles natives globales du module (aucune pour l'instant).
pub fn register(_globals: &mut HashMap<String, Value>) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(value: Value, method: &str) -> Result<Value, RuntimeError> {
        dispatch_method(method, &[value])?.ok_or_else(|| RuntimeError::ObjectFieldNotFound {
            name: method.to_string(),
            suggestion: None,
        })
    }

    #[test]
    fn bytes_to_utf8_decodes_multibyte_unicode() {
        let text = "Kastel café 😀";
        let bytes = Value::new_bytes(text.as_bytes().to_vec());

        assert_eq!(
            call(bytes.clone(), "to_utf8")
                .unwrap()
                .as_string_value()
                .as_deref(),
            Some(text)
        );
        assert_eq!(
            call(bytes.clone(), "size").unwrap(),
            Value::Integer(text.len() as i64)
        );
        assert_eq!(
            call(bytes, "to_string")
                .unwrap()
                .as_string_value()
                .as_deref(),
            Some(
                "Bytes([75, 97, 115, 116, 101, 108, 32, 99, 97, 102, 195, 169, 32, 240, 159, 152, 128])"
            )
        );
    }

    #[test]
    fn bytes_to_utf8_rejects_invalid_sequences() {
        let invalid = Value::new_bytes(vec![0xC3, 0x28]);
        let error = call(invalid, "to_utf8").unwrap_err();
        assert!(matches!(error, RuntimeError::FormatError(message) if message.contains("octet 0")));
    }

    #[test]
    fn equal_bytes_use_content_equality_and_hashing() {
        let left = Value::new_bytes(vec![1, 2, 3]);
        let right = Value::new_bytes(vec![1, 2, 3]);
        assert!(Value::key_equals(&left, &right));
        assert_eq!(left.key_hash(), right.key_hash());
        assert!(Value::equals(left, right));
    }

    #[test]
    fn bytes_get_returns_an_unsigned_octet_and_checks_bounds() {
        let bytes = Value::new_bytes(vec![0, 127, 128, 255]);
        assert_eq!(
            dispatch_method("get", &[bytes.clone(), Value::Integer(3)]).unwrap(),
            Some(Value::Integer(255))
        );
        assert!(matches!(
            dispatch_method("get", &[bytes, Value::Integer(4)]),
            Err(RuntimeError::IndexOutOfBounds)
        ));
    }
}
