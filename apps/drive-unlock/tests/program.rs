//! What the built program asks of Windows.
#![cfg(windows)]
#![allow(clippy::unwrap_used)] // Helpers in test files aren't recognised as tests.

/// Windows otherwise reads a program from the stick a piece at a time, as it
/// is needed, and ends it on the spot when a piece can no longer be read.
#[test]
fn windows_reads_all_of_it_before_running_it_from_a_stick() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_huter-unlock")).unwrap();
    // The file header says where the PE header is, whose flags follow 22 bytes on.
    let header = u32::from_le_bytes(program[0x3c..0x40].try_into().unwrap()) as usize;
    let flags = u16::from_le_bytes(program[header + 22..header + 24].try_into().unwrap());
    // IMAGE_FILE_REMOVABLE_RUN_FROM_SWAP and IMAGE_FILE_NET_RUN_FROM_SWAP.
    assert_eq!(flags & 0x0c00, 0x0c00, "flags are {flags:#06x}");
}
