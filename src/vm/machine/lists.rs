use super::VirtualMachine;

use crate::{error::runtime_error::RuntimeError, runtime::value::Value};

impl VirtualMachine {
    pub(crate) fn op_list(&mut self, count: usize) -> Result<(), RuntimeError> {
        if self.stack.len() < count {
            return Err(RuntimeError::StackUnderflow);
        }

        let start = self.stack.len() - count;
        // Les valeurs sont DÉPLACÉES hors de la pile : ni clone ni
        // décrément de compteur de références par élément.
        let values = self.stack.split_off(start);

        self.push(Value::new_list(values));

        Ok(())
    }

    pub(crate) fn op_get_list_index(&mut self) -> Result<(), RuntimeError> {
        if self.stack.len() < 2 {
            return Err(RuntimeError::StackUnderflow);
        }

        let len = self.stack.len();
        let list = self.stack[len - 2].clone();
        let index = Self::list_index(self.stack[len - 1].clone())?;

        let value = list.list_get(index)?;

        self.stack.truncate(len - 2);
        self.push(value);

        Ok(())
    }

    pub(crate) fn op_set_list_index(&mut self) -> Result<(), RuntimeError> {
        if self.stack.len() < 3 {
            return Err(RuntimeError::StackUnderflow);
        }

        let len = self.stack.len();
        let list = self.stack[len - 3].clone();
        let index = Self::list_index(self.stack[len - 2].clone())?;
        let value = self.stack[len - 1].clone();

        list.list_set(index, value)?;

        self.stack.truncate(len - 3);

        Ok(())
    }

    pub(crate) fn op_list_length(&mut self) -> Result<(), RuntimeError> {
        let value = self.peek()?.clone();

        // Utilisé par les motifs de tableau (`[a, b]`), qui vérifient la
        // taille avant de lier leurs éléments. Ce n'est PAS `x.size()`
        // (voir `stdlib::list::native_size`). List puis, à défaut, Tuple.
        let length = match value.list_len() {
            Ok(length) => length,
            Err(_) => value.tuple_len()?,
        } as i64;

        self.pop()?;
        self.push(Value::Integer(length));

        Ok(())
    }

    fn list_index(value: Value) -> Result<usize, RuntimeError> {
        match value {
            Value::Integer(index) if index >= 0 => {
                usize::try_from(index).map_err(|_| RuntimeError::TypeError)
            }

            Value::Float(index)
                if index.is_finite()
                    && index >= 0.0
                    && index.fract() == 0.0
                    && index <= usize::MAX as f64 =>
            {
                Ok(index as usize)
            }

            _ => Err(RuntimeError::ListIndexNotInteger),
        }
    }
}
