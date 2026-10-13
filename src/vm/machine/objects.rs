use super::VirtualMachine;

use crate::{
    error::runtime_error::RuntimeError,
    runtime::{object::Object, value::Value},
};

impl VirtualMachine {
    pub(crate) fn op_object(&mut self, pair_count: usize) -> Result<(), RuntimeError> {
        let total = pair_count
            .checked_mul(2)
            .ok_or(RuntimeError::InvalidFunction)?;

        if self.stack.len() < total {
            return Err(RuntimeError::StackUnderflow);
        }

        let start = self.stack.len() - total;
        let mut fields = Vec::with_capacity(pair_count);

        for index in 0..pair_count {
            let base = start + index * 2;

            fields.push((self.stack[base].clone(), self.stack[base + 1].clone()));
        }

        // Construire le Dict avant de retirer les opérandes : si une réservation
        // échoue, la pile reste intacte et l'erreur reste récupérable.
        let object = Value::try_new_dict(fields)?;
        self.stack.truncate(start);
        self.push(object);

        Ok(())
    }

    /// `{ name: v, ... }` : chaque couple est (nom en chaîne, valeur).
    pub(crate) fn op_record(&mut self, pair_count: usize) -> Result<(), RuntimeError> {
        let total = pair_count
            .checked_mul(2)
            .ok_or(RuntimeError::InvalidFunction)?;

        if self.stack.len() < total {
            return Err(RuntimeError::StackUnderflow);
        }

        let start = self.stack.len() - total;
        let mut fields = Vec::with_capacity(pair_count);

        for index in 0..pair_count {
            let base = start + index * 2;

            let name = self.stack[base]
                .as_string_value()
                .ok_or(RuntimeError::TypeError)?;

            fields.push((name, self.stack[base + 1].clone()));
        }

        self.stack.truncate(start);
        self.push(Value::new_record(fields));

        Ok(())
    }

    pub(crate) fn op_get_string_index(&mut self) -> Result<(), RuntimeError> {
        if self.stack.len() < 2 {
            return Err(RuntimeError::StackUnderflow);
        }

        let len = self.stack.len();
        let string = self.stack[len - 2].clone();
        let index_value = self.stack[len - 1].clone();
        let index = match index_value {
            Value::Integer(index) if index >= 0 => {
                usize::try_from(index).map_err(|_| RuntimeError::IndexOutOfBounds)?
            }
            Value::Integer(_) => return Err(RuntimeError::IndexOutOfBounds),
            _ => return Err(RuntimeError::TypeError),
        };

        let value = match &string {
            Value::Object(handle) => {
                let object = handle.borrow();
                let Object::String(text) = &*object else {
                    return Err(RuntimeError::NotIndexable);
                };

                text.chars()
                    .nth(index)
                    .map(|character| Value::new_string(character.to_string()))
                    .ok_or(RuntimeError::IndexOutOfBounds)?
            }
            _ => return Err(RuntimeError::NotIndexable),
        };

        self.stack.truncate(len - 2);
        self.push(value);

        Ok(())
    }

    pub(crate) fn op_get_bytes_index(&mut self) -> Result<(), RuntimeError> {
        if self.stack.len() < 2 {
            return Err(RuntimeError::StackUnderflow);
        }

        let len = self.stack.len();
        let bytes_value = self.stack[len - 2].clone();
        let index_value = self.stack[len - 1].clone();
        let index = match index_value {
            Value::Integer(index) if index >= 0 => {
                usize::try_from(index).map_err(|_| RuntimeError::IndexOutOfBounds)?
            }
            Value::Integer(_) => return Err(RuntimeError::IndexOutOfBounds),
            _ => return Err(RuntimeError::TypeError),
        };

        let Value::Object(handle) = bytes_value else {
            return Err(RuntimeError::NotIndexable);
        };
        let object = handle.borrow();
        let Object::Bytes(bytes) = &*object else {
            return Err(RuntimeError::NotIndexable);
        };
        let byte = *bytes.get(index).ok_or(RuntimeError::IndexOutOfBounds)?;

        self.stack.truncate(len - 2);
        self.push(Value::Integer(i64::from(byte)));
        Ok(())
    }

    pub(crate) fn op_get_dict_index(&mut self) -> Result<(), RuntimeError> {
        if self.stack.len() < 2 {
            return Err(RuntimeError::StackUnderflow);
        }

        let len = self.stack.len();
        let dict = self.stack[len - 2].clone();
        let index = self.stack[len - 1].clone();

        let value = match &dict {
            Value::Object(handle) => {
                let object = handle.borrow();

                if matches!(&*object, Object::Dict(_)) {
                    drop(object);
                    dict.dict_get(&index)?
                } else {
                    return Err(RuntimeError::NotIndexable);
                }
            }

            _ => return Err(RuntimeError::NotIndexable),
        };

        self.stack.truncate(len - 2);
        self.push(value);

        Ok(())
    }

    pub(crate) fn op_set_dict_index(&mut self) -> Result<(), RuntimeError> {
        if self.stack.len() < 3 {
            return Err(RuntimeError::StackUnderflow);
        }

        let len = self.stack.len();
        let dict = self.stack[len - 3].clone();
        let index = self.stack[len - 2].clone();
        let value = self.stack[len - 1].clone();

        match &dict {
            Value::Object(handle) => {
                let object = handle.borrow();

                if matches!(&*object, Object::Dict(_)) {
                    drop(object);
                    dict.dict_set(&index, value)?;
                } else {
                    return Err(RuntimeError::NotIndexable);
                }
            }

            _ => return Err(RuntimeError::NotIndexable),
        }

        self.stack.truncate(len - 3);

        Ok(())
    }
}
