use std::cell::Ref;

use super::{CallFrame, VirtualMachine};

use crate::{
    error::runtime_error::RuntimeError, runtime::closure::Closure, runtime::gc_handle::Gc,
    runtime::object::Object, runtime::value::Value,
};

pub(crate) fn frame_closure(handle: &Gc<Object>) -> Ref<'_, Closure> {
    Ref::map(handle.borrow(), |object| match object {
        Object::Closure(closure) => closure,

        _ => unreachable!("CallFrame.closure est toujours un Object::Closure"),
    })
}

impl VirtualMachine {
    #[inline]
    pub(crate) fn current_frame(&self) -> Result<&CallFrame, RuntimeError> {
        self.frames.last().ok_or(RuntimeError::InvalidFunction)
    }

    #[inline]
    pub(crate) fn current_frame_mut(&mut self) -> Result<&mut CallFrame, RuntimeError> {
        self.frames.last_mut().ok_or(RuntimeError::InvalidFunction)
    }

    #[inline(always)]
    pub(crate) fn read_byte(&mut self) -> Result<u8, RuntimeError> {
        #[cfg(feature = "profile")]
        self.profile_read_byte();

        let frame = self
            .frames
            .last_mut()
            .ok_or(RuntimeError::InvalidFunction)?;

        let ip = frame.ip;

        if ip >= frame.chunk.code.len() {
            return Err(RuntimeError::InvalidFunction);
        }

        // La vérification ci-dessus garantit que l'accès est valide.
        let byte = unsafe { *frame.chunk.code.get_unchecked(ip) };

        frame.ip = ip + 1;

        Ok(byte)
    }

    #[inline(always)]
    pub(crate) fn read_short(&mut self) -> Result<u16, RuntimeError> {
        #[cfg(feature = "profile")]
        {
            self.profile_read_byte();
            self.profile_read_byte();
        }

        let frame = self
            .frames
            .last_mut()
            .ok_or(RuntimeError::InvalidFunction)?;

        let ip = frame.ip;

        if ip.checked_add(1).is_none() || ip + 1 >= frame.chunk.code.len() {
            return Err(RuntimeError::InvalidFunction);
        }

        let high = frame.chunk.code[ip] as u16;
        let low = frame.chunk.code[ip + 1] as u16;

        frame.ip = ip + 2;

        Ok((high << 8) | low)
    }

    #[inline]
    pub(crate) fn read_constant(&self, index: u16) -> Result<Value, RuntimeError> {
        self.current_frame()?
            .chunk
            .constants
            .get(index as usize)
            .cloned()
            .ok_or(RuntimeError::InvalidFunction)
    }

    /// Lit l'indice de constante d'une instruction : 1 octet, ou 2 octets
    /// (grand-boutiste) quand l'instruction était précédée de `Wide`.
    #[inline(always)]
    pub(crate) fn read_constant_operand(&mut self, wide: bool) -> Result<u16, RuntimeError> {
        if wide {
            self.read_short()
        } else {
            Ok(u16::from(self.read_byte()?))
        }
    }

    #[inline(always)]
    pub(crate) fn read_constant_byte(&mut self, wide: bool) -> Result<Value, RuntimeError> {
        let index = self.read_constant_operand(wide)?;

        self.read_constant(index)
    }

    /// Synchronise `current_line`/`current_column` (lues pour enrichir les
    /// erreurs) avec l'instruction en cours : `behind` octets avant `ip`.
    #[inline]
    pub(crate) fn sync_position(&mut self, behind: usize) -> Result<(), RuntimeError> {
        let frame = self.current_frame()?;
        let (line, column) = frame.chunk.position_at(frame.ip.saturating_sub(behind));

        self.current_line = line;
        self.current_column = column;

        Ok(())
    }
}
