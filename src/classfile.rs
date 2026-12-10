use std::collections::HashMap;

pub const ACC_PUBLIC: u16 = 0x0001;
pub const ACC_PRIVATE: u16 = 0x0002;
pub const ACC_PROTECTED: u16 = 0x0004;
pub const ACC_STATIC: u16 = 0x0008;
pub const ACC_FINAL: u16 = 0x0010;
pub const ACC_SUPER: u16 = 0x0020;
pub const ACC_SYNCHRONIZED: u16 = 0x0020;
pub const ACC_INTERFACE: u16 = 0x0200;
pub const ACC_ABSTRACT: u16 = 0x0400;
pub const ACC_NATIVE: u16 = 0x0100;

#[derive(Debug, Clone)]
pub enum CpEntry {
    Empty,
    Utf8(String),
    Integer(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    Class(u16),
    String(u16),
    Fieldref { class_index: u16, name_and_type_index: u16 },
    Methodref { class_index: u16, name_and_type_index: u16 },
    InterfaceMethodref { class_index: u16, name_and_type_index: u16 },
    NameAndType { name_index: u16, descriptor_index: u16 },
    MethodHandle { reference_kind: u8, reference_index: u16 },
    MethodType { descriptor_index: u16 },
    Dynamic { bootstrap_method_attr_index: u16, name_and_type_index: u16 },
    InvokeDynamic { bootstrap_method_attr_index: u16, name_and_type_index: u16 },
    Module(u16),
    Package(u16),
}

#[derive(Debug, Clone)]
pub struct ExceptionHandler {
    pub start_pc: u16,
    pub end_pc: u16,
    pub handler_pc: u16,
    pub catch_type: Option<String>, // None means catch-all (finally)
}

#[derive(Debug, Clone)]
pub struct CodeAttribute {
    pub max_stack: u16,
    pub max_locals: u16,
    pub code: Vec<u8>,
    pub exception_table: Vec<ExceptionHandler>,
    pub line_numbers: Vec<(u16, u16)>,
}

#[derive(Debug, Clone)]
pub enum ConstantVal {
    Int(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    String(String),
}

#[derive(Debug, Clone)]
pub struct FieldInfo {
    pub access_flags: u16,
    pub name: String,
    pub descriptor: String,
    pub constant_value: Option<ConstantVal>,
}

#[derive(Debug, Clone)]
pub struct MethodInfo {
    pub access_flags: u16,
    pub name: String,
    pub descriptor: String,
    pub code: Option<CodeAttribute>,
}

#[derive(Debug, Clone)]
pub struct ClassFile {
    pub minor_version: u16,
    pub major_version: u16,
    pub constant_pool: Vec<CpEntry>,
    pub access_flags: u16,
    pub this_class: String,
    pub super_class: Option<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<FieldInfo>,
    pub methods: Vec<MethodInfo>,
    pub method_map: HashMap<(String, String), usize>,
}

impl ClassFile {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(data);
        let magic = r.u32()?;
        if magic != 0xCAFEBABE {
            return Err(format!("Invalid class file magic: 0x{magic:08X}"));
        }
        let minor_version = r.u16()?;
        let major_version = r.u16()?;
        let cp_count = r.u16()? as usize;
        let mut constant_pool = vec![CpEntry::Empty; cp_count];

        let mut i = 1;
        while i < cp_count {
            let tag = r.u8()?;
            match tag {
                1 => {
                    let len = r.u16()? as usize;
                    let bytes = r.bytes(len)?;
                    constant_pool[i] = CpEntry::Utf8(decode_mutf8(bytes));
                }
                3 => constant_pool[i] = CpEntry::Integer(r.u32()? as i32),
                4 => constant_pool[i] = CpEntry::Float(f32::from_bits(r.u32()?)),
                5 => {
                    let hi = r.u32()? as u64;
                    let lo = r.u32()? as u64;
                    constant_pool[i] = CpEntry::Long(((hi << 32) | lo) as i64);
                    i += 1; // occupies 2 slots
                }
                6 => {
                    let hi = r.u32()? as u64;
                    let lo = r.u32()? as u64;
                    constant_pool[i] = CpEntry::Double(f64::from_bits((hi << 32) | lo));
                    i += 1; // occupies 2 slots
                }
                7 => constant_pool[i] = CpEntry::Class(r.u16()?),
                8 => constant_pool[i] = CpEntry::String(r.u16()?),
                9 => {
                    constant_pool[i] = CpEntry::Fieldref {
                        class_index: r.u16()?,
                        name_and_type_index: r.u16()?,
                    }
                }
                10 => {
                    constant_pool[i] = CpEntry::Methodref {
                        class_index: r.u16()?,
                        name_and_type_index: r.u16()?,
                    }
                }
                11 => {
                    constant_pool[i] = CpEntry::InterfaceMethodref {
                        class_index: r.u16()?,
                        name_and_type_index: r.u16()?,
                    }
                }
                12 => {
                    constant_pool[i] = CpEntry::NameAndType {
                        name_index: r.u16()?,
                        descriptor_index: r.u16()?,
                    }
                }
                15 => {
                    constant_pool[i] = CpEntry::MethodHandle {
                        reference_kind: r.u8()?,
                        reference_index: r.u16()?,
                    }
                }
                16 => {
                    constant_pool[i] = CpEntry::MethodType {
                        descriptor_index: r.u16()?,
                    }
                }
                17 => {
                    constant_pool[i] = CpEntry::Dynamic {
                        bootstrap_method_attr_index: r.u16()?,
                        name_and_type_index: r.u16()?,
                    }
                }
                18 => {
                    constant_pool[i] = CpEntry::InvokeDynamic {
                        bootstrap_method_attr_index: r.u16()?,
                        name_and_type_index: r.u16()?,
                    }
                }
                19 => constant_pool[i] = CpEntry::Module(r.u16()?),
                20 => constant_pool[i] = CpEntry::Package(r.u16()?),
                _ => return Err(format!("Unsupported constant pool tag {tag} at index {i}")),
            }
            i += 1;
        }

        let access_flags = r.u16()?;
        let this_class_idx = r.u16()?;
        let super_class_idx = r.u16()?;
        let this_class = cp_class_name(&constant_pool, this_class_idx)?;
        let super_class = if super_class_idx == 0 {
            None
        } else {
            Some(cp_class_name(&constant_pool, super_class_idx)?)
        };

        let interfaces_count = r.u16()? as usize;
        let mut interfaces = Vec::with_capacity(interfaces_count);
        for _ in 0..interfaces_count {
            let idx = r.u16()?;
            interfaces.push(cp_class_name(&constant_pool, idx)?);
        }

        let fields_count = r.u16()? as usize;
        let mut fields = Vec::with_capacity(fields_count);
        for _ in 0..fields_count {
            let af = r.u16()?;
            let name = cp_utf8(&constant_pool, r.u16()?)?.to_string();
            let descriptor = cp_utf8(&constant_pool, r.u16()?)?.to_string();
            let attr_count = r.u16()? as usize;
            let mut constant_value = None;
            for _ in 0..attr_count {
                let attr_name = cp_utf8(&constant_pool, r.u16()?)?;
                let attr_len = r.u32()? as usize;
                let attr_bytes = r.bytes(attr_len)?;
                if attr_name == "ConstantValue" && attr_bytes.len() == 2 {
                    let cv_idx = u16::from_be_bytes([attr_bytes[0], attr_bytes[1]]) as usize;
                    constant_value = match constant_pool.get(cv_idx) {
                        Some(CpEntry::Integer(v)) => Some(ConstantVal::Int(*v)),
                        Some(CpEntry::Float(v)) => Some(ConstantVal::Float(*v)),
                        Some(CpEntry::Long(v)) => Some(ConstantVal::Long(*v)),
                        Some(CpEntry::Double(v)) => Some(ConstantVal::Double(*v)),
                        Some(CpEntry::String(s_idx)) => {
                            Some(ConstantVal::String(cp_utf8(&constant_pool, *s_idx)?.to_string()))
                        }
                        _ => None,
                    };
                }
            }
            fields.push(FieldInfo {
                access_flags: af,
                name,
                descriptor,
                constant_value,
            });
        }

        let methods_count = r.u16()? as usize;
        let mut methods = Vec::with_capacity(methods_count);
        let mut method_map = HashMap::with_capacity(methods_count);
        for idx in 0..methods_count {
            let af = r.u16()?;
            let name = cp_utf8(&constant_pool, r.u16()?)?.to_string();
            let descriptor = cp_utf8(&constant_pool, r.u16()?)?.to_string();
            let attr_count = r.u16()? as usize;
            let mut code = None;
            for _ in 0..attr_count {
                let attr_name = cp_utf8(&constant_pool, r.u16()?)?;
                let attr_len = r.u32()? as usize;
                let attr_bytes = r.bytes(attr_len)?;
                if attr_name == "Code" {
                    code = Some(parse_code_attribute(attr_bytes, &constant_pool)?);
                }
            }
            method_map.insert((name.clone(), descriptor.clone()), idx);
            methods.push(MethodInfo {
                access_flags: af,
                name,
                descriptor,
                code,
            });
        }

        // Skip class attributes
        let class_attr_count = r.u16()? as usize;
        for _ in 0..class_attr_count {
            let _name_idx = r.u16()?;
            let len = r.u32()? as usize;
            let _ = r.bytes(len)?;
        }

        Ok(ClassFile {
            minor_version,
            major_version,
            constant_pool,
            access_flags,
            this_class,
            super_class,
            interfaces,
            fields,
            methods,
            method_map,
        })
    }

    pub fn cp_utf8(&self, idx: u16) -> Result<&str, String> {
        cp_utf8(&self.constant_pool, idx)
    }

    pub fn cp_class(&self, idx: u16) -> Result<String, String> {
        cp_class_name(&self.constant_pool, idx)
    }

    pub fn cp_member_ref(&self, idx: u16) -> Result<(String, String, String), String> {
        match self.constant_pool.get(idx as usize) {
            Some(
                CpEntry::Fieldref {
                    class_index,
                    name_and_type_index,
                }
                | CpEntry::Methodref {
                    class_index,
                    name_and_type_index,
                }
                | CpEntry::InterfaceMethodref {
                    class_index,
                    name_and_type_index,
                },
            ) => {
                let cls = self.cp_class(*class_index)?;
                let (name, desc) = self.cp_name_and_type(*name_and_type_index)?;
                Ok((cls, name.to_string(), desc.to_string()))
            }
            _ => Err(format!("CP index {idx} is not a member ref")),
        }
    }

    pub fn cp_name_and_type(&self, idx: u16) -> Result<(&str, &str), String> {
        match self.constant_pool.get(idx as usize) {
            Some(CpEntry::NameAndType {
                name_index,
                descriptor_index,
            }) => Ok((self.cp_utf8(*name_index)?, self.cp_utf8(*descriptor_index)?)),
            _ => Err(format!("CP index {idx} is not NameAndType")),
        }
    }
}

fn parse_code_attribute(data: &[u8], cp: &[CpEntry]) -> Result<CodeAttribute, String> {
    let mut r = Reader::new(data);
    let max_stack = r.u16()?;
    let max_locals = r.u16()?;
    let code_len = r.u32()? as usize;
    let code = r.bytes(code_len)?.to_vec();

    let exc_len = r.u16()? as usize;
    let mut exception_table = Vec::with_capacity(exc_len);
    for _ in 0..exc_len {
        let start_pc = r.u16()?;
        let end_pc = r.u16()?;
        let handler_pc = r.u16()?;
        let catch_idx = r.u16()?;
        let catch_type = if catch_idx == 0 {
            None
        } else {
            Some(cp_class_name(cp, catch_idx)?)
        };
        exception_table.push(ExceptionHandler {
            start_pc,
            end_pc,
            handler_pc,
            catch_type,
        });
    }

    let attr_count = r.u16()? as usize;
    let mut line_numbers = Vec::new();
    for _ in 0..attr_count {
        let name = cp_utf8(cp, r.u16()?)?;
        let len = r.u32()? as usize;
        let bytes = r.bytes(len)?;
        if name == "LineNumberTable" && bytes.len() >= 2 {
            let mut lr = Reader::new(bytes);
            if let Ok(count) = lr.u16() {
                for _ in 0..count {
                    if let (Ok(pc), Ok(line)) = (lr.u16(), lr.u16()) {
                        line_numbers.push((pc, line));
                    }
                }
            }
        }
    }

    Ok(CodeAttribute {
        max_stack,
        max_locals,
        code,
        exception_table,
        line_numbers,
    })
}

fn cp_utf8(cp: &[CpEntry], idx: u16) -> Result<&str, String> {
    match cp.get(idx as usize) {
        Some(CpEntry::Utf8(s)) => Ok(s.as_str()),
        _ => Err(format!("CP index {idx} is not Utf8")),
    }
}

fn cp_class_name(cp: &[CpEntry], idx: u16) -> Result<String, String> {
    match cp.get(idx as usize) {
        Some(CpEntry::Class(name_idx)) => Ok(cp_utf8(cp, *name_idx)?.to_string()),
        _ => Err(format!("CP index {idx} is not Class")),
    }
}

/// Decodes JVM Modified UTF-8 (handles 0xC0 0x80 for NUL and CESU-8 surrogates).
pub fn decode_mutf8(bytes: &[u8]) -> String {
    let mut utf16 = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b & 0x80 == 0 {
            utf16.push(b as u16);
            i += 1;
        } else if (b & 0xE0) == 0xC0 && i + 1 < bytes.len() {
            let b2 = bytes[i + 1];
            let ch = (((b & 0x1F) as u16) << 6) | ((b2 & 0x3F) as u16);
            utf16.push(ch);
            i += 2;
        } else if (b & 0xF0) == 0xE0 && i + 2 < bytes.len() {
            let b2 = bytes[i + 1];
            let b3 = bytes[i + 2];
            let ch = (((b & 0x0F) as u16) << 12)
                | (((b2 & 0x3F) as u16) << 6)
                | ((b3 & 0x3F) as u16);
            utf16.push(ch);
            i += 3;
        } else {
            utf16.push(0xFFFD);
            i += 1;
        }
    }
    String::from_utf16_lossy(&utf16)
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn u8(&mut self) -> Result<u8, String> {
        if self.pos >= self.data.len() {
            return Err("Unexpected EOF reading u8".into());
        }
        let v = self.data[self.pos];
        self.pos += 1;
        Ok(v)
    }
    fn u16(&mut self) -> Result<u16, String> {
        let b = self.bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, String> {
        let b = self.bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos + n > self.data.len() {
            return Err(format!("Unexpected EOF reading {n} bytes at {}", self.pos));
        }
        let slice = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }
}
