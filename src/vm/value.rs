pub type ObjRef = usize;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Ref(Option<ObjRef>),
    ReturnAddress(usize),
}

impl Value {
    pub fn is_cat2(&self) -> bool {
        matches!(self, Value::Long(_) | Value::Double(_))
    }

    pub fn as_int(&self) -> Result<i32, String> {
        match *self {
            Value::Int(v) => Ok(v),
            other => Err(format!("Expected Int, got {other:?}")),
        }
    }

    pub fn as_long(&self) -> Result<i64, String> {
        match *self {
            Value::Long(v) => Ok(v),
            other => Err(format!("Expected Long, got {other:?}")),
        }
    }

    pub fn as_float(&self) -> Result<f32, String> {
        match *self {
            Value::Float(v) => Ok(v),
            other => Err(format!("Expected Float, got {other:?}")),
        }
    }

    pub fn as_double(&self) -> Result<f64, String> {
        match *self {
            Value::Double(v) => Ok(v),
            other => Err(format!("Expected Double, got {other:?}")),
        }
    }

    pub fn as_ref(&self) -> Result<Option<ObjRef>, String> {
        match *self {
            Value::Ref(r) => Ok(r),
            other => Err(format!("Expected Ref, got {other:?}")),
        }
    }

    pub fn default_for_descriptor(desc: &str) -> Self {
        match desc.as_bytes().first().copied() {
            Some(b'J') => Value::Long(0),
            Some(b'F') => Value::Float(0.0),
            Some(b'D') => Value::Double(0.0),
            Some(b'L' | b'[') => Value::Ref(None),
            _ => Value::Int(0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaType {
    Void,
    Byte,
    Char,
    Double,
    Float,
    Int,
    Long,
    Short,
    Boolean,
    Ref,
}

impl JavaType {
    pub fn is_cat2(&self) -> bool {
        matches!(self, JavaType::Long | JavaType::Double)
    }
}

pub fn parse_method_descriptor(desc: &str) -> Result<(Vec<JavaType>, JavaType), String> {
    let bytes = desc.as_bytes();
    if bytes.first() != Some(&b'(') {
        return Err(format!("Invalid method descriptor: {desc}"));
    }
    let mut i = 1;
    let mut params = Vec::new();
    while i < bytes.len() && bytes[i] != b')' {
        let (ty, next) = parse_field_type(bytes, i)?;
        params.push(ty);
        i = next;
    }
    if i >= bytes.len() || bytes[i] != b')' {
        return Err(format!("Missing ')' in method descriptor: {desc}"));
    }
    i += 1;
    let (ret, _) = if bytes.get(i) == Some(&b'V') {
        (JavaType::Void, i + 1)
    } else {
        parse_field_type(bytes, i)?
    };
    Ok((params, ret))
}

fn parse_field_type(bytes: &[u8], mut i: usize) -> Result<(JavaType, usize), String> {
    if i >= bytes.len() {
        return Err("Unexpected end of descriptor".into());
    }
    match bytes[i] {
        b'B' => Ok((JavaType::Byte, i + 1)),
        b'C' => Ok((JavaType::Char, i + 1)),
        b'D' => Ok((JavaType::Double, i + 1)),
        b'F' => Ok((JavaType::Float, i + 1)),
        b'I' => Ok((JavaType::Int, i + 1)),
        b'J' => Ok((JavaType::Long, i + 1)),
        b'S' => Ok((JavaType::Short, i + 1)),
        b'Z' => Ok((JavaType::Boolean, i + 1)),
        b'L' => {
            while i < bytes.len() && bytes[i] != b';' {
                i += 1;
            }
            if i >= bytes.len() {
                return Err("Unterminated L...; in descriptor".into());
            }
            Ok((JavaType::Ref, i + 1))
        }
        b'[' => {
            while i < bytes.len() && bytes[i] == b'[' {
                i += 1;
            }
            let (_, next) = parse_field_type(bytes, i)?;
            Ok((JavaType::Ref, next))
        }
        ch => Err(format!("Unknown descriptor char: {}", ch as char)),
    }
}
