#[cfg(feature = "profile")]
use crate::bytecode::chunk::OpCode;

use super::VirtualMachine;

#[cfg(feature = "profile")]
impl VirtualMachine {
    #[inline(always)]
    pub(crate) fn profile_instruction(&mut self, instruction: u8) {
        self.profile_counts[instruction as usize] += 1;
    }

    #[inline(always)]
    pub(crate) fn profile_read_byte(&mut self) {
        self.profile_read_bytes += 1;
    }

    pub(crate) fn print_profile(&self) {
        let total: u64 = self.profile_counts.iter().sum();

        let mut entries = self
            .profile_counts
            .iter()
            .enumerate()
            .filter_map(|(instruction, &count)| {
                if count == 0 {
                    return None;
                }

                let name = match OpCode::try_from(instruction as u8) {
                    Ok(opcode) => format!("{opcode:?}"),
                    Err(_) => format!("Unknown(0x{instruction:02X})"),
                };

                Some((name, count))
            })
            .collect::<Vec<_>>();

        entries.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.1));

        eprintln!();
        eprintln!("========== KASTEL VM PROFILE ==========");
        eprintln!("instructions: {total}");
        eprintln!("read_byte calls: {}", self.profile_read_bytes);

        if total != 0 {
            eprintln!(
                "read_byte / instruction: {:.3}",
                self.profile_read_bytes as f64 / total as f64
            );
        }

        eprintln!();
        eprintln!("{:<28} {:>12} {:>10}", "Opcode", "count", "share");
        eprintln!("{:-<28} {:-<12} {:-<10}", "", "", "");

        for (name, count) in entries {
            let percentage = if total == 0 {
                0.0
            } else {
                (count as f64 / total as f64) * 100.0
            };

            eprintln!("{:<28} {:>12} {:>9.2}%", name, count, percentage);
        }

        eprintln!("========================================");
    }
}

#[cfg(not(feature = "profile"))]
#[allow(dead_code)]
impl VirtualMachine {
    #[inline(always)]
    pub(crate) fn profile_instruction(&mut self, _instruction: u8) {}

    #[inline(always)]
    pub(crate) fn profile_read_byte(&mut self) {}

    pub(crate) fn print_profile(&self) {}
}
