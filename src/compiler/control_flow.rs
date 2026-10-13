use super::him::{Expression, Statement};
use crate::bytecode::chunk::OpCode;
use crate::error::compile_error::CompileError;

use super::compiler::Compiler;

impl Compiler {
    pub(crate) fn compile_if(
        &mut self,
        condition: &Expression,
        then_branch: &[Statement],
        else_branch: Option<&Vec<Statement>>,
    ) -> Result<(), CompileError> {
        // --------------------------------------------------------
        // CONDITION
        // --------------------------------------------------------
        self.compile_expression(condition)?;

        // JumpIfFalse conserve la condition sur la pile.
        let else_jump = self.emit_jump(OpCode::JumpIfFalse);

        // --------------------------------------------------------
        // THEN
        // --------------------------------------------------------
        // La condition est vraie : on peut la supprimer maintenant.
        self.emit_opcode(OpCode::Pop);

        // Les branches if/else sont des portées distinctes, comme dans le
        // vérificateur de types. Sans cela, une variable déclarée seulement
        // dans une branche réserve un slot même si cette branche n'est pas
        // exécutée ; les Pop ultérieurs peuvent alors déséquilibrer la pile.
        self.begin_scope();

        for statement in then_branch {
            self.compile_statement(statement)?;
        }

        self.end_scope();

        // Toujours sauter par-dessus le ELSE après le THEN.
        let end_jump = self.emit_jump(OpCode::Jump);

        // --------------------------------------------------------
        // ELSE
        // --------------------------------------------------------
        self.patch_jump(else_jump)?;

        // La condition false est toujours sur la pile.
        self.emit_opcode(OpCode::Pop);

        if let Some(else_branch) = else_branch {
            self.begin_scope();

            for statement in else_branch {
                self.compile_statement(statement)?;
            }

            self.end_scope();
        }

        // --------------------------------------------------------
        // END
        // --------------------------------------------------------
        self.patch_jump(end_jump)?;

        Ok(())
    }
}
