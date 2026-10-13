use std::collections::HashMap;
use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{error::runtime_error::RuntimeError, runtime::object::Object, runtime::value::Value};

fn parse_number(value: &Value) -> Result<f64, RuntimeError> {
    match value {
        Value::Integer(value) => Ok(*value as f64),

        Value::Float(value) => Ok(*value),

        Value::Boolean(value) => Ok(if *value { 1.0 } else { 0.0 }),

        _ => {
            let string = value.as_string_value().ok_or(RuntimeError::TypeError)?;

            string
                .trim()
                .parse::<f64>()
                .map_err(|_| RuntimeError::TypeError)
        }
    }
}

pub fn native_int(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    if let Value::Integer(value) = args[0] {
        return Ok(Value::Integer(value));
    }

    let value = parse_number(&args[0])?;

    // i64 est représenté en f64 avec une borne supérieure
    // exclusive de 2^63.
    const I64_MAX_EXCLUSIVE: f64 = 9_223_372_036_854_775_808.0;

    if value.is_nan() {
        return Err(RuntimeError::TypeError);
    }

    if !value.is_finite() || value < i64::MIN as f64 || value >= I64_MAX_EXCLUSIVE {
        return Err(RuntimeError::IntegerOverflow {
            operation: "conversion en entier",
        });
    }

    Ok(Value::Integer(value.trunc() as i64))
}

pub fn native_float(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    Ok(Value::Float(parse_number(&args[0])?))
}

pub fn native_str(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    Ok(Value::new_string(args[0].to_string()))
}

pub fn native_bool(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    Ok(Value::Boolean(args[0].is_truthy()))
}

pub fn native_type(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    let name = match &args[0] {
        Value::Integer(_) => "int".to_string(),

        Value::Float(_) => "float".to_string(),

        Value::Boolean(_) => "bool".to_string(),

        Value::None => "None".to_string(),

        Value::Range { .. } => "range".to_string(),

        Value::NativeFunction(_) => "function".to_string(),

        Value::Object(handle) => match &*handle.borrow() {
            Object::String(_) => "string".to_string(),
            Object::Bytes(_) => "Bytes".to_string(),
            Object::List(_) => "list".to_string(),
            Object::Option(_) => "Option".to_string(),
            Object::Result { .. } => "Result".to_string(),
            Object::Error { .. } => "Err".to_string(),
            Object::Tuple(_) => "tuple".to_string(),
            Object::Set(_) => "set".to_string(),
            Object::Dict(_) => "dict".to_string(),
            Object::Record(_) => "record".to_string(),
            Object::Function(_) | Object::Closure(_) | Object::Overloads { .. } => {
                "function".to_string()
            }
            Object::Iterator(_) => "iterator".to_string(),
            Object::Task(_) => "Task".to_string(),
            Object::Channel(_) => "Channel".to_string(),
            Object::Mutex(_) => "Mutex".to_string(),
            Object::Semaphore(_) => "Semaphore".to_string(),
            Object::WaitGroup(_) => "WaitGroup".to_string(),
            Object::Barrier(_) => "Barrier".to_string(),
            Object::RwLock(_) => "RwLock".to_string(),
            Object::Event(_) => "Event".to_string(),
            Object::Condvar(_) => "Condvar".to_string(),
            Object::Network(network) => network.borrow().type_name().to_string(),
            Object::File(_) => "File".to_string(),
            Object::OpenOptions(_) => "OpenOptions".to_string(),
            Object::BufReader(_) => "BufReader".to_string(),
            Object::BufWriter(_) => "BufWriter".to_string(),
            Object::Module(_) => "module".to_string(),

            Object::BoundMethod { .. } => "function".to_string(),

            Object::Class { .. } => "class".to_string(),

            Object::Interface { .. } => "interface".to_string(),

            Object::Enum { name, .. } => name.clone(),

            Object::EnumVariant { enum_name, .. } => enum_name.clone(),

            Object::Instance { class, .. } => match class.as_ref() {
                Some(class_handle) => {
                    let class_ref = class_handle.borrow();

                    match &*class_ref {
                        Object::Class { name, .. } => name.clone(),
                        _ => "instance".to_string(),
                    }
                }
                None => "instance".to_string(),
            },
        },
    };

    Ok(Value::new_string(name))
}

pub fn native_clock(args: &[Value]) -> Result<Value, RuntimeError> {
    if !args.is_empty() {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 0,
            found: args.len(),
        });
    }

    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| RuntimeError::NativeError)?;

    Ok(Value::Float(elapsed.as_secs_f64()))
}

pub fn native_cwd(args: &[Value]) -> Result<Value, RuntimeError> {
    if !args.is_empty() {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 0,
            found: args.len(),
        });
    }

    let path = env::current_dir().map_err(|_| RuntimeError::NativeError)?;

    Ok(Value::new_string(path.to_string_lossy().into_owned()))
}

pub fn native_env(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    let name = args[0].as_string_value().ok_or(RuntimeError::TypeError)?;

    match env::var(name) {
        Ok(value) => Ok(Value::new_string(value)),

        Err(env::VarError::NotPresent) => Ok(Value::None),

        Err(env::VarError::NotUnicode(_)) => Err(RuntimeError::NativeError),
    }
}

pub fn register(globals: &mut HashMap<String, Value>) {
    globals.insert("int".to_string(), Value::NativeFunction(native_int));

    globals.insert("float".to_string(), Value::NativeFunction(native_float));

    globals.insert("str".to_string(), Value::NativeFunction(native_str));

    globals.insert("bool".to_string(), Value::NativeFunction(native_bool));

    globals.insert("type".to_string(), Value::NativeFunction(native_type));

    globals.insert("clock".to_string(), Value::NativeFunction(native_clock));

    globals.insert("cwd".to_string(), Value::NativeFunction(native_cwd));

    globals.insert("env".to_string(), Value::NativeFunction(native_env));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(value: &str) -> Value {
        Value::new_string(value.to_string())
    }

    #[test]
    fn clock_is_a_finite_non_negative_epoch_timestamp() {
        let value = native_clock(&[]).unwrap();

        match value {
            Value::Float(value) => {
                assert!(value.is_finite());
                assert!(value >= 0.0);
            }
            other => panic!("float attendu, reçu {other:?}"),
        }
    }

    #[test]
    fn cwd_matches_the_host_current_directory() {
        let value = native_cwd(&[]).unwrap();
        let expected = std::env::current_dir()
            .unwrap()
            .to_string_lossy()
            .into_owned();

        assert_eq!(value, Value::new_string(expected));
    }

    #[test]
    fn environment_lookup_distinguishes_missing_variables() {
        let value = native_env(&[string("KASTEL_STD_NON_EXISTENT_ENV_9F2D")]).unwrap();
        assert_eq!(value, Value::None);
    }

    #[test]
    fn system_natives_enforce_argument_contracts() {
        assert!(matches!(
            native_clock(&[Value::None]),
            Err(RuntimeError::WrongArgumentCount { .. })
        ));
        assert!(matches!(
            native_cwd(&[Value::None]),
            Err(RuntimeError::WrongArgumentCount { .. })
        ));
        assert!(matches!(
            native_env(&[]),
            Err(RuntimeError::WrongArgumentCount { .. })
        ));
        assert!(matches!(
            native_env(&[Value::Integer(1)]),
            Err(RuntimeError::TypeError)
        ));
    }
}
