use std::collections::HashMap;

use crate::{error::runtime_error::RuntimeError, runtime::value::Value};

/// Construit un mutex coopératif.
/// Le verrouillage/déverrouillage exige une tâche Kastel active.
pub fn native_mutex(args: &[Value]) -> Result<Value, RuntimeError> {
    if !args.is_empty() {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 0,
            found: args.len(),
        });
    }

    Ok(Value::new_mutex())
}

pub fn register(globals: &mut HashMap<String, Value>) {
    globals.insert(
        "__kastel_sync_mutex".into(),
        Value::NativeFunction(native_mutex),
    );
}
