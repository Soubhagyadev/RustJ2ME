use crate::classfile::CpEntry;
use crate::vm::heap::ArrayData;
use crate::vm::value::{JavaType, ObjRef, Value};
use crate::vm::{ResolvedMethod, StepOutcome, ThreadStatus, Vm, build_call_frame, count_args, natives};

pub fn step_one(vm: &mut Vm, tid: usize) -> Result<StepOutcome, String> {
    if vm.threads[tid].frames.is_empty() {
        return Ok(StepOutcome::Finished);
    }
    vm.total_instructions += 1;

    let frame = vm.threads[tid].frames.last().unwrap();
    let cf = frame.class_file.clone();
    let method_idx = frame.method_idx;
    let op_pc = frame.pc;
    let code = &cf.methods[method_idx]
        .code
        .as_ref()
        .ok_or_else(|| "Executing method without Code".to_string())?
        .code;

    if op_pc >= code.len() {
        return Err(format!(
            "PC out of bounds ({op_pc} >= {}) in {}.{}",
            code.len(),
            cf.this_class,
            cf.methods[method_idx].name
        ));
    }

    let op = code[op_pc];
    // Helpers for reading operands from `code`
    let read_u8 = |offset: usize| -> u8 { code[op_pc + offset] };
    let read_i8 = |offset: usize| -> i8 { code[op_pc + offset] as i8 };
    let read_u16 = |offset: usize| -> u16 {
        u16::from_be_bytes([code[op_pc + offset], code[op_pc + offset + 1]])
    };
    let read_i16 = |offset: usize| -> i16 {
        i16::from_be_bytes([code[op_pc + offset], code[op_pc + offset + 1]])
    };
    let read_i32 = |offset: usize| -> i32 {
        i32::from_be_bytes([
            code[op_pc + offset],
            code[op_pc + offset + 1],
            code[op_pc + offset + 2],
            code[op_pc + offset + 3],
        ])
    };

    macro_rules! frame_mut {
        () => {
            vm.threads[tid].frames.last_mut().unwrap()
        };
    }

    macro_rules! pop {
        () => {
            frame_mut!()
                .stack
                .pop()
                .ok_or_else(|| format!("Stack underflow at op 0x{op:02X} pc={op_pc}"))?
        };
    }

    macro_rules! push {
        ($v:expr) => {
            frame_mut!().stack.push($v)
        };
    }

    macro_rules! advance {
        ($n:expr) => {
            frame_mut!().pc = op_pc + $n
        };
    }

    macro_rules! branch_rel {
        ($off:expr) => {
            frame_mut!().pc = (op_pc as isize + $off as isize) as usize
        };
    }

    macro_rules! throw_exc {
        ($cls:expr, $msg:expr) => {{
            frame_mut!().pc = op_pc;
            vm.throw_exception(tid, $cls, $msg)?;
            return Ok(StepOutcome::Continue);
        }};
    }

    match op {
        // Constants
        0x00 => advance!(1), // nop
        0x01 => {
            push!(Value::Ref(None));
            advance!(1);
        }
        0x02..=0x08 => {
            push!(Value::Int(op as i32 - 0x03));
            advance!(1);
        }
        0x09 => {
            push!(Value::Long(0));
            advance!(1);
        }
        0x0A => {
            push!(Value::Long(1));
            advance!(1);
        }
        0x0B => {
            push!(Value::Float(0.0));
            advance!(1);
        }
        0x0C => {
            push!(Value::Float(1.0));
            advance!(1);
        }
        0x0D => {
            push!(Value::Float(2.0));
            advance!(1);
        }
        0x0E => {
            push!(Value::Double(0.0));
            advance!(1);
        }
        0x0F => {
            push!(Value::Double(1.0));
            advance!(1);
        }
        0x10 => {
            // bipush
            push!(Value::Int(read_i8(1) as i32));
            advance!(2);
        }
        0x11 => {
            // sipush
            push!(Value::Int(read_i16(1) as i32));
            advance!(3);
        }
        0x12 => {
            // ldc
            let idx = read_u8(1) as u16;
            let v = load_constant(vm, &cf, idx)?;
            push!(v);
            advance!(2);
        }
        0x13 => {
            // ldc_w
            let idx = read_u16(1);
            let v = load_constant(vm, &cf, idx)?;
            push!(v);
            advance!(3);
        }
        0x14 => {
            // ldc2_w
            let idx = read_u16(1);
            let v = load_constant(vm, &cf, idx)?;
            push!(v);
            advance!(3);
        }

        // Loads
        0x15..=0x19 => {
            let idx = read_u8(1) as usize;
            let v = frame_mut!().locals[idx];
            push!(v);
            advance!(2);
        }
        0x1A..=0x1D => {
            let idx = (op - 0x1A) as usize;
            let v = frame_mut!().locals[idx];
            push!(v);
            advance!(1);
        }
        0x1E..=0x21 => {
            let idx = (op - 0x1E) as usize;
            let v = frame_mut!().locals[idx];
            push!(v);
            advance!(1);
        }
        0x22..=0x25 => {
            let idx = (op - 0x22) as usize;
            let v = frame_mut!().locals[idx];
            push!(v);
            advance!(1);
        }
        0x26..=0x29 => {
            let idx = (op - 0x26) as usize;
            let v = frame_mut!().locals[idx];
            push!(v);
            advance!(1);
        }
        0x2A..=0x2D => {
            let idx = (op - 0x2A) as usize;
            let v = frame_mut!().locals[idx];
            push!(v);
            advance!(1);
        }

        // Array loads
        0x2E..=0x35 => {
            let index = pop!().as_int()?;
            let arr_ref = match pop!().as_ref()? {
                Some(r) => r,
                None => throw_exc!("java/lang/NullPointerException", "Array load on null"),
            };
            let arr = vm
                .heap
                .get_array(arr_ref)
                .ok_or_else(|| "Not an array".to_string())?;
            if index < 0 || (index as usize) >= arr.data.len() {
                throw_exc!(
                    "java/lang/ArrayIndexOutOfBoundsException",
                    &format!("Index {index} out of bounds for length {}", arr.data.len())
                );
            }
            let i = index as usize;
            let val = match (&arr.data, op) {
                (ArrayData::Int(v), 0x2E) => Value::Int(v[i]),
                (ArrayData::Long(v), 0x2F) => Value::Long(v[i]),
                (ArrayData::Float(v), 0x30) => Value::Float(v[i]),
                (ArrayData::Double(v), 0x31) => Value::Double(v[i]),
                (ArrayData::Ref(v), 0x32) => Value::Ref(v[i]),
                (ArrayData::Byte(v), 0x33) => Value::Int(v[i] as i32),
                (ArrayData::Bool(v), 0x33) => Value::Int(if v[i] { 1 } else { 0 }),
                (ArrayData::Char(v), 0x34) => Value::Int(v[i] as i32),
                (ArrayData::Short(v), 0x35) => Value::Int(v[i] as i32),
                _ => return Err(format!("Mismatched array load 0x{op:02X} on {:?}", arr.class_name)),
            };
            push!(val);
            advance!(1);
        }

        // Stores
        0x36..=0x3A => {
            let idx = read_u8(1) as usize;
            let v = pop!();
            let f = frame_mut!();
            if idx >= f.locals.len() {
                f.locals.resize(idx + 2, Value::Int(0));
            }
            f.locals[idx] = v;
            advance!(2);
        }
        0x3B..=0x3E => {
            let idx = (op - 0x3B) as usize;
            let v = pop!();
            frame_mut!().locals[idx] = v;
            advance!(1);
        }
        0x3F..=0x42 => {
            let idx = (op - 0x3F) as usize;
            let v = pop!();
            frame_mut!().locals[idx] = v;
            advance!(1);
        }
        0x43..=0x46 => {
            let idx = (op - 0x43) as usize;
            let v = pop!();
            frame_mut!().locals[idx] = v;
            advance!(1);
        }
        0x47..=0x4A => {
            let idx = (op - 0x47) as usize;
            let v = pop!();
            frame_mut!().locals[idx] = v;
            advance!(1);
        }
        0x4B..=0x4E => {
            let idx = (op - 0x4B) as usize;
            let v = pop!();
            frame_mut!().locals[idx] = v;
            advance!(1);
        }

        // Array stores
        0x4F..=0x56 => {
            let val = pop!();
            let index = pop!().as_int()?;
            let arr_ref = match pop!().as_ref()? {
                Some(r) => r,
                None => throw_exc!("java/lang/NullPointerException", "Array store on null"),
            };
            let len = vm
                .heap
                .get_array(arr_ref)
                .ok_or_else(|| "Not an array".to_string())?
                .data
                .len();
            if index < 0 || (index as usize) >= len {
                throw_exc!(
                    "java/lang/ArrayIndexOutOfBoundsException",
                    &format!("Index {index} out of bounds for length {len}")
                );
            }
            let i = index as usize;
            let arr = vm.heap.get_array_mut(arr_ref).unwrap();
            match (&mut arr.data, op) {
                (ArrayData::Int(v), 0x4F) => v[i] = val.as_int()?,
                (ArrayData::Long(v), 0x50) => v[i] = val.as_long()?,
                (ArrayData::Float(v), 0x51) => v[i] = val.as_float()?,
                (ArrayData::Double(v), 0x52) => v[i] = val.as_double()?,
                (ArrayData::Ref(v), 0x53) => v[i] = val.as_ref()?,
                (ArrayData::Byte(v), 0x54) => v[i] = val.as_int()? as i8,
                (ArrayData::Bool(v), 0x54) => v[i] = (val.as_int()? & 1) != 0,
                (ArrayData::Char(v), 0x55) => v[i] = val.as_int()? as u16,
                (ArrayData::Short(v), 0x56) => v[i] = val.as_int()? as i16,
                _ => return Err(format!("Mismatched array store 0x{op:02X}")),
            }
            advance!(1);
        }

        // Stack operations (JVM spec cat1/cat2 accurate)
        0x57 => {
            // pop
            let _ = pop!();
            advance!(1);
        }
        0x58 => {
            // pop2
            let v1 = pop!();
            if !v1.is_cat2() {
                let _ = pop!();
            }
            advance!(1);
        }
        0x59 => {
            // dup
            let v1 = pop!();
            push!(v1);
            push!(v1);
            advance!(1);
        }
        0x5A => {
            // dup_x1
            let v1 = pop!();
            let v2 = pop!();
            push!(v1);
            push!(v2);
            push!(v1);
            advance!(1);
        }
        0x5B => {
            // dup_x2
            let v1 = pop!();
            let v2 = pop!();
            if v2.is_cat2() {
                push!(v1);
                push!(v2);
                push!(v1);
            } else {
                let v3 = pop!();
                push!(v1);
                push!(v3);
                push!(v2);
                push!(v1);
            }
            advance!(1);
        }
        0x5C => {
            // dup2
            let v1 = pop!();
            if v1.is_cat2() {
                push!(v1);
                push!(v1);
            } else {
                let v2 = pop!();
                push!(v2);
                push!(v1);
                push!(v2);
                push!(v1);
            }
            advance!(1);
        }
        0x5D => {
            // dup2_x1
            let v1 = pop!();
            if v1.is_cat2() {
                let v2 = pop!();
                push!(v1);
                push!(v2);
                push!(v1);
            } else {
                let v2 = pop!();
                let v3 = pop!();
                push!(v2);
                push!(v1);
                push!(v3);
                push!(v2);
                push!(v1);
            }
            advance!(1);
        }
        0x5E => {
            // dup2_x2
            let v1 = pop!();
            if v1.is_cat2() {
                let v2 = pop!();
                if v2.is_cat2() {
                    push!(v1);
                    push!(v2);
                    push!(v1);
                } else {
                    let v3 = pop!();
                    push!(v1);
                    push!(v3);
                    push!(v2);
                    push!(v1);
                }
            } else {
                let v2 = pop!();
                let v3 = pop!();
                if v3.is_cat2() {
                    push!(v2);
                    push!(v1);
                    push!(v3);
                    push!(v2);
                    push!(v1);
                } else {
                    let v4 = pop!();
                    push!(v2);
                    push!(v1);
                    push!(v4);
                    push!(v3);
                    push!(v2);
                    push!(v1);
                }
            }
            advance!(1);
        }
        0x5F => {
            // swap
            let v1 = pop!();
            let v2 = pop!();
            push!(v1);
            push!(v2);
            advance!(1);
        }

        // Math
        0x60 => {
            let b = pop!().as_int()?;
            let a = pop!().as_int()?;
            push!(Value::Int(a.wrapping_add(b)));
            advance!(1);
        }
        0x61 => {
            let b = pop!().as_long()?;
            let a = pop!().as_long()?;
            push!(Value::Long(a.wrapping_add(b)));
            advance!(1);
        }
        0x62 => {
            let b = pop!().as_float()?;
            let a = pop!().as_float()?;
            push!(Value::Float(a + b));
            advance!(1);
        }
        0x63 => {
            let b = pop!().as_double()?;
            let a = pop!().as_double()?;
            push!(Value::Double(a + b));
            advance!(1);
        }
        0x64 => {
            let b = pop!().as_int()?;
            let a = pop!().as_int()?;
            push!(Value::Int(a.wrapping_sub(b)));
            advance!(1);
        }
        0x65 => {
            let b = pop!().as_long()?;
            let a = pop!().as_long()?;
            push!(Value::Long(a.wrapping_sub(b)));
            advance!(1);
        }
        0x66 => {
            let b = pop!().as_float()?;
            let a = pop!().as_float()?;
            push!(Value::Float(a - b));
            advance!(1);
        }
        0x67 => {
            let b = pop!().as_double()?;
            let a = pop!().as_double()?;
            push!(Value::Double(a - b));
            advance!(1);
        }
        0x68 => {
            let b = pop!().as_int()?;
            let a = pop!().as_int()?;
            push!(Value::Int(a.wrapping_mul(b)));
            advance!(1);
        }
        0x69 => {
            let b = pop!().as_long()?;
            let a = pop!().as_long()?;
            push!(Value::Long(a.wrapping_mul(b)));
            advance!(1);
        }
        0x6A => {
            let b = pop!().as_float()?;
            let a = pop!().as_float()?;
            push!(Value::Float(a * b));
            advance!(1);
        }
        0x6B => {
            let b = pop!().as_double()?;
            let a = pop!().as_double()?;
            push!(Value::Double(a * b));
            advance!(1);
        }
        0x6C => {
            let b = pop!().as_int()?;
            let a = pop!().as_int()?;
            if b == 0 {
                throw_exc!("java/lang/ArithmeticException", "/ by zero");
            }
            push!(Value::Int(a.wrapping_div(b)));
            advance!(1);
        }
        0x6D => {
            let b = pop!().as_long()?;
            let a = pop!().as_long()?;
            if b == 0 {
                throw_exc!("java/lang/ArithmeticException", "/ by zero");
            }
            push!(Value::Long(a.wrapping_div(b)));
            advance!(1);
        }
        0x6E => {
            let b = pop!().as_float()?;
            let a = pop!().as_float()?;
            push!(Value::Float(a / b));
            advance!(1);
        }
        0x6F => {
            let b = pop!().as_double()?;
            let a = pop!().as_double()?;
            push!(Value::Double(a / b));
            advance!(1);
        }
        0x70 => {
            let b = pop!().as_int()?;
            let a = pop!().as_int()?;
            if b == 0 {
                throw_exc!("java/lang/ArithmeticException", "/ by zero");
            }
            push!(Value::Int(a.wrapping_rem(b)));
            advance!(1);
        }
        0x71 => {
            let b = pop!().as_long()?;
            let a = pop!().as_long()?;
            if b == 0 {
                throw_exc!("java/lang/ArithmeticException", "/ by zero");
            }
            push!(Value::Long(a.wrapping_rem(b)));
            advance!(1);
        }
        0x72 => {
            let b = pop!().as_float()?;
            let a = pop!().as_float()?;
            push!(Value::Float(a % b));
            advance!(1);
        }
        0x73 => {
            let b = pop!().as_double()?;
            let a = pop!().as_double()?;
            push!(Value::Double(a % b));
            advance!(1);
        }
        0x74 => {
            let a = pop!().as_int()?;
            push!(Value::Int(a.wrapping_neg()));
            advance!(1);
        }
        0x75 => {
            let a = pop!().as_long()?;
            push!(Value::Long(a.wrapping_neg()));
            advance!(1);
        }
        0x76 => {
            let a = pop!().as_float()?;
            push!(Value::Float(-a));
            advance!(1);
        }
        0x77 => {
            let a = pop!().as_double()?;
            push!(Value::Double(-a));
            advance!(1);
        }
        0x78 => {
            let s = pop!().as_int()? & 0x1F;
            let a = pop!().as_int()?;
            push!(Value::Int(a.wrapping_shl(s as u32)));
            advance!(1);
        }
        0x79 => {
            let s = pop!().as_int()? & 0x3F;
            let a = pop!().as_long()?;
            push!(Value::Long(a.wrapping_shl(s as u32)));
            advance!(1);
        }
        0x7A => {
            let s = pop!().as_int()? & 0x1F;
            let a = pop!().as_int()?;
            push!(Value::Int(a.wrapping_shr(s as u32)));
            advance!(1);
        }
        0x7B => {
            let s = pop!().as_int()? & 0x3F;
            let a = pop!().as_long()?;
            push!(Value::Long(a.wrapping_shr(s as u32)));
            advance!(1);
        }
        0x7C => {
            let s = pop!().as_int()? & 0x1F;
            let a = pop!().as_int()? as u32;
            push!(Value::Int(a.wrapping_shr(s as u32) as i32));
            advance!(1);
        }
        0x7D => {
            let s = pop!().as_int()? & 0x3F;
            let a = pop!().as_long()? as u64;
            push!(Value::Long(a.wrapping_shr(s as u32) as i64));
            advance!(1);
        }
        0x7E => {
            let b = pop!().as_int()?;
            let a = pop!().as_int()?;
            push!(Value::Int(a & b));
            advance!(1);
        }
        0x7F => {
            let b = pop!().as_long()?;
            let a = pop!().as_long()?;
            push!(Value::Long(a & b));
            advance!(1);
        }
        0x80 => {
            let b = pop!().as_int()?;
            let a = pop!().as_int()?;
            push!(Value::Int(a | b));
            advance!(1);
        }
        0x81 => {
            let b = pop!().as_long()?;
            let a = pop!().as_long()?;
            push!(Value::Long(a | b));
            advance!(1);
        }
        0x82 => {
            let b = pop!().as_int()?;
            let a = pop!().as_int()?;
            push!(Value::Int(a ^ b));
            advance!(1);
        }
        0x83 => {
            let b = pop!().as_long()?;
            let a = pop!().as_long()?;
            push!(Value::Long(a ^ b));
            advance!(1);
        }
        0x84 => {
            // iinc
            let idx = read_u8(1) as usize;
            let inc = read_i8(2) as i32;
            let cur = frame_mut!().locals[idx].as_int()?;
            frame_mut!().locals[idx] = Value::Int(cur.wrapping_add(inc));
            advance!(3);
        }

        // Conversions
        0x85 => {
            let v = pop!().as_int()?;
            push!(Value::Long(v as i64));
            advance!(1);
        }
        0x86 => {
            let v = pop!().as_int()?;
            push!(Value::Float(v as f32));
            advance!(1);
        }
        0x87 => {
            let v = pop!().as_int()?;
            push!(Value::Double(v as f64));
            advance!(1);
        }
        0x88 => {
            let v = pop!().as_long()?;
            push!(Value::Int(v as i32));
            advance!(1);
        }
        0x89 => {
            let v = pop!().as_long()?;
            push!(Value::Float(v as f32));
            advance!(1);
        }
        0x8A => {
            let v = pop!().as_long()?;
            push!(Value::Double(v as f64));
            advance!(1);
        }
        0x8B => {
            let v = pop!().as_float()?;
            push!(Value::Int(if v.is_nan() { 0 } else { v as i32 }));
            advance!(1);
        }
        0x8C => {
            let v = pop!().as_float()?;
            push!(Value::Long(if v.is_nan() { 0 } else { v as i64 }));
            advance!(1);
        }
        0x8D => {
            let v = pop!().as_float()?;
            push!(Value::Double(v as f64));
            advance!(1);
        }
        0x8E => {
            let v = pop!().as_double()?;
            push!(Value::Int(if v.is_nan() { 0 } else { v as i32 }));
            advance!(1);
        }
        0x8F => {
            let v = pop!().as_double()?;
            push!(Value::Long(if v.is_nan() { 0 } else { v as i64 }));
            advance!(1);
        }
        0x90 => {
            let v = pop!().as_double()?;
            push!(Value::Float(v as f32));
            advance!(1);
        }
        0x91 => {
            let v = pop!().as_int()?;
            push!(Value::Int((v as i8) as i32));
            advance!(1);
        }
        0x92 => {
            let v = pop!().as_int()?;
            push!(Value::Int((v as u16) as i32));
            advance!(1);
        }
        0x93 => {
            let v = pop!().as_int()?;
            push!(Value::Int((v as i16) as i32));
            advance!(1);
        }

        // Comparisons
        0x94 => {
            let b = pop!().as_long()?;
            let a = pop!().as_long()?;
            push!(Value::Int(a.cmp(&b) as i32));
            advance!(1);
        }
        0x95 | 0x96 => {
            let b = pop!().as_float()?;
            let a = pop!().as_float()?;
            let res = if a.is_nan() || b.is_nan() {
                if op == 0x96 { 1 } else { -1 }
            } else if a > b {
                1
            } else if a < b {
                -1
            } else {
                0
            };
            push!(Value::Int(res));
            advance!(1);
        }
        0x97 | 0x98 => {
            let b = pop!().as_double()?;
            let a = pop!().as_double()?;
            let res = if a.is_nan() || b.is_nan() {
                if op == 0x98 { 1 } else { -1 }
            } else if a > b {
                1
            } else if a < b {
                -1
            } else {
                0
            };
            push!(Value::Int(res));
            advance!(1);
        }

        // Branches
        0x99..=0x9E => {
            let v = pop!().as_int()?;
            let cond = match op {
                0x99 => v == 0,
                0x9A => v != 0,
                0x9B => v < 0,
                0x9C => v >= 0,
                0x9D => v > 0,
                0x9E => v <= 0,
                _ => unreachable!(),
            };
            if cond {
                branch_rel!(read_i16(1));
            } else {
                advance!(3);
            }
        }
        0x9F..=0xA4 => {
            let b = pop!().as_int()?;
            let a = pop!().as_int()?;
            let cond = match op {
                0x9F => a == b,
                0xA0 => a != b,
                0xA1 => a < b,
                0xA2 => a >= b,
                0xA3 => a > b,
                0xA4 => a <= b,
                _ => unreachable!(),
            };
            if cond {
                branch_rel!(read_i16(1));
            } else {
                advance!(3);
            }
        }
        0xA5 | 0xA6 => {
            let b = pop!().as_ref()?;
            let a = pop!().as_ref()?;
            let cond = if op == 0xA5 { a == b } else { a != b };
            if cond {
                branch_rel!(read_i16(1));
            } else {
                advance!(3);
            }
        }
        0xA7 => {
            // goto
            branch_rel!(read_i16(1));
        }
        0xA8 => {
            // jsr
            push!(Value::ReturnAddress(op_pc + 3));
            branch_rel!(read_i16(1));
        }
        0xA9 => {
            // ret
            let idx = read_u8(1) as usize;
            match frame_mut!().locals[idx] {
                Value::ReturnAddress(target) => frame_mut!().pc = target,
                other => return Err(format!("ret expected ReturnAddress, got {other:?}")),
            }
        }
        0xAA => {
            // tableswitch
            let idx = pop!().as_int()?;
            let pad = (4 - ((op_pc + 1) % 4)) % 4;
            let base = 1 + pad;
            let default_off = read_i32(base);
            let low = read_i32(base + 4);
            let high = read_i32(base + 8);
            let off = if idx >= low && idx <= high {
                read_i32(base + 12 + ((idx - low) as usize) * 4)
            } else {
                default_off
            };
            branch_rel!(off);
        }
        0xAB => {
            // lookupswitch
            let key = pop!().as_int()?;
            let pad = (4 - ((op_pc + 1) % 4)) % 4;
            let base = 1 + pad;
            let default_off = read_i32(base);
            let npairs = read_i32(base + 4) as usize;
            let mut off = default_off;
            for p in 0..npairs {
                let m = read_i32(base + 8 + p * 8);
                if m == key {
                    off = read_i32(base + 12 + p * 8);
                    break;
                }
            }
            branch_rel!(off);
        }

        // Returns
        0xAC..=0xB0 => {
            let ret_val = pop!();
            vm.threads[tid].frames.pop();
            vm.threads[tid].last_return = Some(ret_val);
            if let Some(caller) = vm.threads[tid].frames.last_mut() {
                caller.stack.push(ret_val);
            }
        }
        0xB1 => {
            // return
            vm.threads[tid].frames.pop();
        }

        // Fields
        0xB2 => {
            // getstatic
            let idx = read_u16(1);
            let (cls, name, desc) = cf.cp_member_ref(idx)?;
            vm.ensure_class_initialized(&cls)?;
            let owner = vm.resolve_static_field_owner(&cls, &name, &desc);
            let val = vm
                .static_fields
                .get(&(owner, name, desc.clone()))
                .copied()
                .unwrap_or_else(|| Value::default_for_descriptor(&desc));
            push!(val);
            advance!(3);
        }
        0xB3 => {
            // putstatic
            let idx = read_u16(1);
            let (cls, name, desc) = cf.cp_member_ref(idx)?;
            let val = pop!();
            vm.ensure_class_initialized(&cls)?;
            let owner = vm.resolve_static_field_owner(&cls, &name, &desc);
            vm.static_fields.insert((owner, name, desc), val);
            advance!(3);
        }
        0xB4 => {
            // getfield
            let idx = read_u16(1);
            let (cls, name, desc) = cf.cp_member_ref(idx)?;
            let obj_ref = match pop!().as_ref()? {
                Some(r) => r,
                None => throw_exc!(
                    "java/lang/NullPointerException",
                    &format!("getfield {name} on null")
                ),
            };
            let key = vm.resolve_instance_field_key(&cls, &name, &desc);
            let val = vm
                .heap
                .get_obj(obj_ref)
                .and_then(|o| o.fields.get(&key).copied())
                .unwrap_or_else(|| Value::default_for_descriptor(&desc));
            push!(val);
            advance!(3);
        }
        0xB5 => {
            // putfield
            let idx = read_u16(1);
            let (cls, name, desc) = cf.cp_member_ref(idx)?;
            let val = pop!();
            let obj_ref = match pop!().as_ref()? {
                Some(r) => r,
                None => throw_exc!(
                    "java/lang/NullPointerException",
                    &format!("putfield {name} on null")
                ),
            };
            let key = vm.resolve_instance_field_key(&cls, &name, &desc);
            if let Some(o) = vm.heap.get_obj_mut(obj_ref) {
                o.fields.insert(key, val);
            }
            advance!(3);
        }

        // Method invocations
        0xB6..=0xB9 => {
            let idx = read_u16(1);
            let step_len = if op == 0xB9 { 5 } else { 3 };
            let (cls, name, desc) = cf.cp_member_ref(idx)?;
            let is_static = op == 0xB8;
            let (param_types, ret_type) = count_args(&desc, is_static)?;
            let mut args = vec![Value::Int(0); param_types.len()];
            for i in (0..param_types.len()).rev() {
                args[i] = pop!();
            }

            // Advance caller PC BEFORE pushing callee frame or running native
            // (so return lands on the next instruction; exceptions save op_pc if needed)
            advance!(step_len);

            if is_static {
                vm.ensure_class_initialized(&cls)?;
            }

            let dispatch_cls = if is_static || op == 0xB7 {
                // invokestatic / invokespecial
                if !is_static && args[0].as_ref()?.is_none() {
                    frame_mut!().pc = op_pc;
                    vm.throw_exception(
                        tid,
                        "java/lang/NullPointerException",
                        &format!("invokespecial {cls}.{name} on null"),
                    )?;
                    return Ok(StepOutcome::Continue);
                }
                cls.clone()
            } else {
                // invokevirtual / invokeinterface: dynamic dispatch on receiver's runtime class
                let recv = match args[0].as_ref()? {
                    Some(r) => r,
                    None => {
                        frame_mut!().pc = op_pc;
                        vm.throw_exception(
                            tid,
                            "java/lang/NullPointerException",
                            &format!("invokevirtual {cls}.{name} on null"),
                        )?;
                        return Ok(StepOutcome::Continue);
                    }
                };
                vm.heap
                    .get(recv)
                    .map(|e| e.class_name().to_string())
                    .unwrap_or_else(|| cls.clone())
            };

            let resolved = vm
                .resolve_method(&dispatch_cls, &name, &desc)
                .ok_or_else(|| format!("Method not found: {dispatch_cls}.{name}{desc}"))?;

            match resolved {
                ResolvedMethod::Java {
                    class_file,
                    method_idx: m_idx,
                } => {
                    let new_frame = build_call_frame(class_file, m_idx, &args)?;
                    vm.threads[tid].frames.push(new_frame);
                }
                ResolvedMethod::Native {
                    class_name,
                    method_name,
                    descriptor,
                } => {
                    // Save op_pc in case native throws an exception
                    let saved_next_pc = frame_mut!().pc;
                    frame_mut!().pc = op_pc;
                    match natives::dispatch(vm, &class_name, &method_name, &descriptor, args) {
                        Ok(ret_opt) => {
                            // Restore next_pc if native didn't alter frames/throw
                            if let Some(f) = vm.threads[tid].frames.last_mut() {
                                if f.pc == op_pc {
                                    f.pc = saved_next_pc;
                                }
                                if ret_type != JavaType::Void {
                                    let rv = ret_opt.unwrap_or_else(|| {
                                        Value::default_for_descriptor(
                                            descriptor.split(')').nth(1).unwrap_or("I"),
                                        )
                                    });
                                    f.stack.push(rv);
                                }
                            }
                            if vm.threads[tid].status != ThreadStatus::Runnable {
                                return Ok(StepOutcome::Blocked);
                            }
                        }
                        Err(e) => {
                            // Native requested a Java exception via prefix "EX:<Class>:<msg>"
                            if let Some(rest) = e.strip_prefix("EX:") {
                                let (ecls, emsg) =
                                    rest.split_once(':').unwrap_or((rest, ""));
                                vm.throw_exception(tid, ecls, emsg)?;
                                return Ok(StepOutcome::Continue);
                            }
                            return Err(e);
                        }
                    }
                }
            }
        }

        // invokedynamic (minimal support for javac StringConcatFactory)
        0xBA => {
            let idx = read_u16(1);
            let (_bsm, name, desc) = match cf.constant_pool.get(idx as usize) {
                Some(CpEntry::InvokeDynamic {
                    bootstrap_method_attr_index,
                    name_and_type_index,
                }) => {
                    let (n, d) = cf.cp_name_and_type(*name_and_type_index)?;
                    (*bootstrap_method_attr_index, n.to_string(), d.to_string())
                }
                _ => return Err(format!("Invalid invokedynamic CP index {idx}")),
            };
            let (param_types, _) = count_args(&desc, true)?;
            let mut args = vec![Value::Int(0); param_types.len()];
            for i in (0..param_types.len()).rev() {
                args[i] = pop!();
            }
            if name == "makeConcatWithConstants" || name == "makeConcat" {
                let mut s = String::new();
                for a in args {
                    s.push_str(&natives::value_to_string(vm, a));
                }
                let r = vm.heap.alloc_string(&s);
                push!(Value::Ref(Some(r)));
                advance!(5);
            } else {
                return Err(format!("Unsupported invokedynamic: {name}{desc}"));
            }
        }

        // Object & array allocation
        0xBB => {
            // new
            let idx = read_u16(1);
            let cls = cf.cp_class(idx)?;
            let obj_ref = vm.instantiate_object(&cls)?;
            push!(Value::Ref(Some(obj_ref)));
            advance!(3);
        }
        0xBC => {
            // newarray
            let atype = read_u8(1);
            let count = pop!().as_int()?;
            if count < 0 {
                throw_exc!("java/lang/NegativeArraySizeException", &format!("{count}"));
            }
            let n = count as usize;
            let (cls, data) = match atype {
                4 => ("[Z", ArrayData::Bool(vec![false; n])),
                5 => ("[C", ArrayData::Char(vec![0; n])),
                6 => ("[F", ArrayData::Float(vec![0.0; n])),
                7 => ("[D", ArrayData::Double(vec![0.0; n])),
                8 => ("[B", ArrayData::Byte(vec![0; n])),
                9 => ("[S", ArrayData::Short(vec![0; n])),
                10 => ("[I", ArrayData::Int(vec![0; n])),
                11 => ("[J", ArrayData::Long(vec![0; n])),
                _ => return Err(format!("Invalid newarray type {atype}")),
            };
            let arr_ref = vm.heap.alloc_array(cls.into(), data);
            push!(Value::Ref(Some(arr_ref)));
            advance!(2);
        }
        0xBD => {
            // anewarray
            let idx = read_u16(1);
            let elem_cls = cf.cp_class(idx)?;
            let count = pop!().as_int()?;
            if count < 0 {
                throw_exc!("java/lang/NegativeArraySizeException", &format!("{count}"));
            }
            let arr_cls = if elem_cls.starts_with('[') {
                format!("[{elem_cls}")
            } else {
                format!("[L{elem_cls};")
            };
            let arr_ref = vm
                .heap
                .alloc_array(arr_cls, ArrayData::Ref(vec![None; count as usize]));
            push!(Value::Ref(Some(arr_ref)));
            advance!(3);
        }
        0xBE => {
            // arraylength
            let arr_ref = match pop!().as_ref()? {
                Some(r) => r,
                None => throw_exc!("java/lang/NullPointerException", "arraylength on null"),
            };
            let len = vm
                .heap
                .get_array(arr_ref)
                .ok_or_else(|| "arraylength on non-array".to_string())?
                .data
                .len() as i32;
            push!(Value::Int(len));
            advance!(1);
        }
        0xBF => {
            // athrow
            let exc_ref = match pop!().as_ref()? {
                Some(r) => r,
                None => throw_exc!("java/lang/NullPointerException", "athrow null"),
            };
            frame_mut!().pc = op_pc;
            vm.throw_object(tid, exc_ref)?;
            return Ok(StepOutcome::Continue);
        }
        0xC0 => {
            // checkcast
            let idx = read_u16(1);
            let target_cls = cf.cp_class(idx)?;
            let val = pop!();
            if let Some(obj_ref) = val.as_ref()? {
                let actual_cls = vm
                    .heap
                    .get(obj_ref)
                    .map(|e| e.class_name().to_string())
                    .unwrap_or_default();
                if !vm.is_subclass_of(&actual_cls, &target_cls) {
                    throw_exc!(
                        "java/lang/ClassCastException",
                        &format!("{actual_cls} cannot be cast to {target_cls}")
                    );
                }
            }
            push!(val);
            advance!(3);
        }
        0xC1 => {
            // instanceof
            let idx = read_u16(1);
            let target_cls = cf.cp_class(idx)?;
            let res = match pop!().as_ref()? {
                None => 0,
                Some(obj_ref) => {
                    let actual_cls = vm
                        .heap
                        .get(obj_ref)
                        .map(|e| e.class_name().to_string())
                        .unwrap_or_default();
                    if vm.is_subclass_of(&actual_cls, &target_cls) {
                        1
                    } else {
                        0
                    }
                }
            };
            push!(Value::Int(res));
            advance!(3);
        }
        0xC2 => {
            // monitorenter
            let obj_ref = pop!().as_ref()?;
            if obj_ref.is_none() {
                throw_exc!("java/lang/NullPointerException", "monitorenter on null");
            }
            advance!(1);
        }
        0xC3 => {
            // monitorexit
            let obj_ref = pop!().as_ref()?;
            if obj_ref.is_none() {
                throw_exc!("java/lang/NullPointerException", "monitorexit on null");
            }
            advance!(1);
        }
        0xC4 => {
            // wide
            let sub = read_u8(1);
            let idx = read_u16(2) as usize;
            match sub {
                0x15..=0x19 => {
                    let v = frame_mut!().locals[idx];
                    push!(v);
                    advance!(4);
                }
                0x36..=0x3A => {
                    let v = pop!();
                    let f = frame_mut!();
                    if idx >= f.locals.len() {
                        f.locals.resize(idx + 2, Value::Int(0));
                    }
                    f.locals[idx] = v;
                    advance!(4);
                }
                0x84 => {
                    let inc = read_i16(4) as i32;
                    let cur = frame_mut!().locals[idx].as_int()?;
                    frame_mut!().locals[idx] = Value::Int(cur.wrapping_add(inc));
                    advance!(6);
                }
                0xA9 => match frame_mut!().locals[idx] {
                    Value::ReturnAddress(target) => frame_mut!().pc = target,
                    other => return Err(format!("wide ret expected ReturnAddress, got {other:?}")),
                },
                _ => return Err(format!("Unsupported wide opcode 0x{sub:02X}")),
            }
        }
        0xC5 => {
            // multianewarray
            let idx = read_u16(1);
            let dims = read_u8(3) as usize;
            let cls = cf.cp_class(idx)?;
            let mut counts = vec![0usize; dims];
            for i in (0..dims).rev() {
                let c = pop!().as_int()?;
                if c < 0 {
                    throw_exc!("java/lang/NegativeArraySizeException", &format!("{c}"));
                }
                counts[i] = c as usize;
            }
            let arr_ref = alloc_multi_array(vm, &cls, &counts)?;
            push!(Value::Ref(Some(arr_ref)));
            advance!(4);
        }
        0xC6 => {
            // ifnull
            if pop!().as_ref()?.is_none() {
                branch_rel!(read_i16(1));
            } else {
                advance!(3);
            }
        }
        0xC7 => {
            // ifnonnull
            if pop!().as_ref()?.is_some() {
                branch_rel!(read_i16(1));
            } else {
                advance!(3);
            }
        }
        0xC8 => {
            // goto_w
            branch_rel!(read_i32(1));
        }
        0xC9 => {
            // jsr_w
            push!(Value::ReturnAddress(op_pc + 5));
            branch_rel!(read_i32(1));
        }

        _ => {
            return Err(format!(
                "Unimplemented JVM opcode 0x{op:02X} at pc={op_pc} in {}.{}",
                cf.this_class, cf.methods[method_idx].name
            ));
        }
    }

    Ok(StepOutcome::Continue)
}

fn load_constant(vm: &mut Vm, cf: &crate::classfile::ClassFile, idx: u16) -> Result<Value, String> {
    match cf.constant_pool.get(idx as usize) {
        Some(CpEntry::Integer(v)) => Ok(Value::Int(*v)),
        Some(CpEntry::Float(v)) => Ok(Value::Float(*v)),
        Some(CpEntry::Long(v)) => Ok(Value::Long(*v)),
        Some(CpEntry::Double(v)) => Ok(Value::Double(*v)),
        Some(CpEntry::String(s_idx)) => {
            let s = cf.cp_utf8(*s_idx)?;
            Ok(Value::Ref(Some(vm.heap.intern_string(s))))
        }
        Some(CpEntry::Class(c_idx)) => {
            let cname = cf.cp_utf8(*c_idx)?;
            let r = vm.get_class_object(cname);
            Ok(Value::Ref(Some(r)))
        }
        other => Err(format!("Unsupported ldc constant at {idx}: {other:?}")),
    }
}

fn alloc_multi_array(vm: &mut Vm, desc: &str, counts: &[usize]) -> Result<ObjRef, String> {
    let n = counts[0];
    if counts.len() == 1 {
        let data = match desc {
            "[Z" => ArrayData::Bool(vec![false; n]),
            "[B" => ArrayData::Byte(vec![0; n]),
            "[C" => ArrayData::Char(vec![0; n]),
            "[S" => ArrayData::Short(vec![0; n]),
            "[I" => ArrayData::Int(vec![0; n]),
            "[J" => ArrayData::Long(vec![0; n]),
            "[F" => ArrayData::Float(vec![0.0; n]),
            "[D" => ArrayData::Double(vec![0.0; n]),
            _ => ArrayData::Ref(vec![None; n]),
        };
        return Ok(vm.heap.alloc_array(desc.to_string(), data));
    }
    let sub_desc = desc.strip_prefix('[').unwrap_or(desc);
    let mut elems = Vec::with_capacity(n);
    for _ in 0..n {
        elems.push(Some(alloc_multi_array(vm, sub_desc, &counts[1..])?));
    }
    Ok(vm.heap.alloc_array(desc.to_string(), ArrayData::Ref(elems)))
}
