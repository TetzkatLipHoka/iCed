/*
	Iced (Dis)Assembler
	C-Compatible Exports

	TetzkatLipHoka 2022-2026
*/

// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
// TextAssembler (feature text_asm, crate iced-x86-textasm): assembles x86-64 text like keystone. It reads the syntax of
// iced's Intel formatter and is tolerant of Capstone/MASM layout (spaces, optional ptr, 0x10/10h, movabs, st(0), ...).
use core::ffi::c_char;
use iced_x86_textasm::{AsmError, LineInfo, TextAssembler as Assembler};
use std::ptr::null_mut;

/// Text assembler handle with the result of its last `TextAssembler_Assemble()`
pub struct TextAssembler {
	assembler: Assembler,
	bytes: Vec<u8>,
	lines: Vec<LineInfo>,
	errors: Vec<AsmError>,
}

/// Creates a text assembler. Returns NULL if `Bitness` isn't 64 (the only one supported). Free it with `IcedFreeMemory()`.
#[no_mangle]
pub extern "C" fn TextAssembler_Create(Bitness: u32) -> *mut TextAssembler {
	match Assembler::new(Bitness) {
		Ok(assembler) => crate::Handles::new_handle(TextAssembler { assembler, bytes: Vec::new(), lines: Vec::new(), errors: Vec::new() }),
		Err(_e) => null_mut(),
	}
}

/// Defines a symbol (an absolute address) that `TextAssembler_Assemble()` resolves like a label, e.g. the jump back
/// into patched code. Returns false if `Name` isn't an identifier or is a register name.
#[no_mangle]
pub unsafe extern "C" fn TextAssembler_DefineSymbol(TextAssembler: *mut TextAssembler, Name: *const c_char, Value: u64) -> bool {
	if TextAssembler.is_null() {
		return false;
	}
	let Some(name) = crate::CallerString::caller_string(Name) else { return false };
	let obj = &mut *TextAssembler;
	obj.assembler.define_symbol(&name, Value)
}

/// Assembles `Text` (UTF-8 or ANSI) at `RIP`: statements are separated by line breaks or ';', `//` starts a comment,
/// `name:` defines a label, `@@:` an anonymous one (`@b`/`@f`: the one before/after), `db`/`dw`/`dd`/`dq` emit data
/// (numbers, symbols, floats in dd/dq, strings: db the bytes, dw UTF-16), `times 3 nop` (or `nop:3`) repeats a statement.
/// Returns the number of bytes (see `TextAssembler_GetBuffer()`,
/// per line `TextAssembler_GetLine()`), 0 if it failed (see `TextAssembler_GetErrorCount()`/`TextAssembler_GetError()`)
/// or if `Text` has no instructions. Line numbers count line breaks, statements separated by ';' share their line.
#[no_mangle]
pub unsafe extern "C" fn TextAssembler_Assemble(TextAssembler: *mut TextAssembler, Text: *const c_char, RIP: u64) -> usize {
	if TextAssembler.is_null() {
		return 0;
	}
	let obj = &mut *TextAssembler;
	obj.bytes.clear();
	obj.lines.clear();
	obj.errors.clear();
	let Some(text) = crate::CallerString::caller_string(Text) else {
		obj.errors.push(AsmError { line: 0, message: "Text is NULL".into() });
		return 0;
	};
	match obj.assembler.assemble_lines(&text, RIP) {
		Ok((bytes, lines)) => {
			obj.bytes = bytes;
			obj.lines = lines;
		}
		Err(errors) => obj.errors = errors,
	}
	obj.bytes.len()
}

/// Copies the bytes of the last `TextAssembler_Assemble()` into `Buffer`: at most `Size` of them, a trailing 0 only if it
/// still fits. The bytes stay in the handle until the next `TextAssembler_Assemble()`.
#[no_mangle]
pub unsafe extern "C" fn TextAssembler_GetBuffer(TextAssembler: *mut TextAssembler, Buffer: *mut u8, Size: usize) -> bool {
	if TextAssembler.is_null() || Buffer.is_null() || Size == 0 {
		return false;
	}
	let obj = &*TextAssembler;
	let bytes = &obj.bytes;
	let n = bytes.len().min(Size);
	core::ptr::copy_nonoverlapping(bytes.as_ptr(), Buffer, n);
	if n < Size {
		*Buffer.add(n) = 0;
	}
	true
}

/// Number of lines with code of the last `TextAssembler_Assemble()` (lines without code, e.g. labels, are left out)
#[no_mangle]
pub unsafe extern "C" fn TextAssembler_GetLineCount(TextAssembler: *mut TextAssembler) -> usize {
	if TextAssembler.is_null() {
		return 0;
	}
	let obj = &*TextAssembler;
	obj.lines.len()
}

/// Gets line `Index` (0-based, in line order) of the last `TextAssembler_Assemble()`: `Line` is the 1-based line number in
/// `Text`, `Address` the address of its first byte, `Size` its number of bytes (each may be NULL). The bytes are at
/// `Address - RIP` in the buffer of `TextAssembler_GetBuffer()`. Returns false if `Index` is out of range.
#[no_mangle]
pub unsafe extern "C" fn TextAssembler_GetLine(
	TextAssembler: *mut TextAssembler, Index: usize, Line: *mut u32, Address: *mut u64, Size: *mut u32,
) -> bool {
	if TextAssembler.is_null() {
		return false;
	}
	let obj = &*TextAssembler;
	let Some(line) = obj.lines.get(Index) else { return false };
	if !Line.is_null() {
		*Line = line.line;
	}
	if !Address.is_null() {
		*Address = line.address;
	}
	if !Size.is_null() {
		*Size = line.size;
	}
	true
}

/// Number of errors of the last `TextAssembler_Assemble()`
#[no_mangle]
pub unsafe extern "C" fn TextAssembler_GetErrorCount(TextAssembler: *mut TextAssembler) -> usize {
	if TextAssembler.is_null() {
		return 0;
	}
	let obj = &*TextAssembler;
	obj.errors.len()
}

/// Gets error `Index` (0-based, sorted by line) of the last `TextAssembler_Assemble()`: `Line` is 1-based (0 if the error
/// isn't tied to a line, may be NULL), `Message` gets the text zero terminated and truncated to `Size` bytes (may be NULL).
/// Returns false if `Index` is out of range.
#[no_mangle]
pub unsafe extern "C" fn TextAssembler_GetError(
	TextAssembler: *mut TextAssembler, Index: usize, Line: *mut u32, Message: *mut u8, Size: usize,
) -> bool {
	if TextAssembler.is_null() {
		return false;
	}
	let obj = &*TextAssembler;
	let Some(error) = obj.errors.get(Index) else { return false };
	if !Line.is_null() {
		*Line = error.line;
	}
	if !Message.is_null() && Size > 0 {
		let n = error.message.len().min(Size - 1);
		core::ptr::copy_nonoverlapping(error.message.as_ptr(), Message, n);
		*Message.add(n) = 0;
	}
	true
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn assemble_errors_free() {
		unsafe {
			assert!(TextAssembler_Create(32).is_null());
			let a = TextAssembler_Create(64);
			assert!(!a.is_null());
			assert!(TextAssembler_DefineSymbol(a, c"back".as_ptr(), 0x2000));
			assert!(!TextAssembler_DefineSymbol(a, c"rax".as_ptr(), 0));
			assert_eq!(TextAssembler_Assemble(a, c"mov eax, 1; jmp back".as_ptr(), 0x1000), 10);
			let mut buf = [0xCCu8; 4];
			assert!(TextAssembler_GetBuffer(a, buf.as_mut_ptr(), buf.len())); // truncated, nothing written past Size
			assert_eq!(buf, [0xB8, 0x01, 0x00, 0x00]);
			let mut buf = [0xCCu8; 12];
			assert!(TextAssembler_GetBuffer(a, buf.as_mut_ptr(), buf.len()));
			assert_eq!(buf, [0xB8, 0x01, 0x00, 0x00, 0x00, 0xE9, 0xF6, 0x0F, 0x00, 0x00, 0x00, 0xCC]);
			assert_eq!(TextAssembler_GetErrorCount(a), 0);
			// both statements are on line 1
			assert_eq!(TextAssembler_GetLineCount(a), 1);
			let (mut line, mut address, mut size) = (0u32, 0u64, 0u32);
			assert!(TextAssembler_GetLine(a, 0, &mut line, &mut address, &mut size));
			assert_eq!((line, address, size), (1, 0x1000, 10));
			assert!(!TextAssembler_GetLine(a, 1, &mut line, null_mut(), null_mut()));
			assert_eq!(TextAssembler_Assemble(a, c"nop\n\nlbl:\nint3".as_ptr(), 0x1000), 2);
			assert_eq!(TextAssembler_GetLineCount(a), 2);
			assert!(TextAssembler_GetLine(a, 1, &mut line, &mut address, &mut size));
			assert_eq!((line, address, size), (4, 0x1001, 1));

			assert_eq!(TextAssembler_Assemble(a, c"nop\nblah eax".as_ptr(), 0x1000), 0);
			assert_eq!(TextAssembler_GetLineCount(a), 0);
			assert_eq!(TextAssembler_GetErrorCount(a), 1);
			let mut line = 0u32;
			let mut msg = [0xCCu8; 8];
			assert!(TextAssembler_GetError(a, 0, &mut line, msg.as_mut_ptr(), msg.len()));
			assert_eq!(line, 2);
			assert_eq!(&msg, b"unknown\0"); // "unknown instruction 'blah'" truncated to 7 + 0
			assert!(!TextAssembler_GetError(a, 1, &mut line, null_mut(), 0));

			assert_eq!(TextAssembler_Assemble(a, core::ptr::null(), 0), 0);
			assert_eq!(TextAssembler_GetErrorCount(a), 1);
			assert!(crate::FreeMemory::IcedFreeMemory(a as *mut u8));
		}
	}
}
