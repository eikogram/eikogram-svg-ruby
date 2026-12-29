//! Input checks for the PostScript page model. Only the format lexer
//! decides which bytes are operators, procedure delimiters or literals.

use super::{Error, Format};
use eikogram_postscript::{tokenize, Token, TokenKind};
use std::collections::HashMap;

fn decode(detail: impl ToString) -> Error {
    Error::Decode {
        format: Format::Ps,
        detail: detail.to_string(),
    }
}

#[derive(Default)]
pub(super) struct Input {
    depth: usize,
    pending: Vec<Token>,
    definitions: HashMap<Vec<u8>, Binding>,
}

#[derive(Clone, Copy)]
enum Binding {
    Number(usize),
    Buffer(usize),
}

impl Input {
    fn tokens(&mut self, text: &str) -> Result<Vec<Token>, Error> {
        let mut tokens = std::mem::take(&mut self.pending);
        let start = tokens.len();
        tokens.extend(tokenize(text).map_err(decode)?);
        for (index, token) in tokens.iter().enumerate().skip(start) {
            match token.kind {
                TokenKind::ProcOpen => self.depth += 1,
                TokenKind::ProcClose => {
                    self.depth = self
                        .depth
                        .checked_sub(1)
                        .ok_or_else(|| decode("unmatched '}' in PostScript program"))?;
                }
                TokenKind::Operator if self.depth == 0 && token.value == b"def" => {
                    self.define(&tokens[..index]);
                }
                _ => {}
            }
        }
        Ok(tokens)
    }

    // Retain simple size and buffer definitions across inline reads. Names
    // inside procedure bodies have no effect until the procedure executes.
    fn define(&mut self, args: &[Token]) {
        let (name, binding) = match args {
            [.., name, count, string]
                if name.kind == TokenKind::Name && operator(string, b"string") =>
            {
                (name, self.size(count).map(Binding::Buffer))
            }
            [.., name, value] if name.kind == TokenKind::Name => (name, self.value(value)),
            _ => return,
        };
        if let Some(binding) = binding {
            self.definitions.insert(name.value.clone(), binding);
        } else {
            self.definitions.remove(&name.value);
        }
    }

    fn value(&self, token: &Token) -> Option<Binding> {
        match token.kind {
            TokenKind::Operator => {
                if let Some(value) = self.definitions.get(&token.value) {
                    return Some(*value);
                }
                // The format lexer emits radix numbers as operator tokens.
                let (base, digits) = std::str::from_utf8(&token.value).ok()?.split_once('#')?;
                let base = base.parse().ok()?;
                if !(2..=36).contains(&base) {
                    return None;
                }
                usize::from_str_radix(digits, base)
                    .ok()
                    .map(Binding::Number)
            }
            TokenKind::Number => {
                let text = std::str::from_utf8(&token.value).ok()?;
                if let Ok(value) = text.parse::<usize>() {
                    return Some(Binding::Number(value));
                }
                let value = text.parse::<f64>().ok()?;
                (value >= 0.0 && value < usize::MAX as f64 && value.fract() == 0.0)
                    .then_some(Binding::Number(value as usize))
            }
            _ => None,
        }
    }

    fn size(&self, token: &Token) -> Option<usize> {
        match self.value(token)? {
            Binding::Number(value) => Some(value),
            Binding::Buffer(_) => None,
        }
    }

    pub(super) fn finish(&mut self, source: &str) -> Result<(), Error> {
        if source.contains(['{', '}']) {
            self.tokens(source)?;
        }
        if self.depth != 0 {
            return Err(decode("unterminated PostScript procedure"));
        }
        Ok(())
    }

    // Feed each program fragment to the lexer once. A read in a procedure
    // is deferred until the image operator takes that procedure as its source.
    pub(super) fn read_length(&mut self, program: &[u8], data: &[u8]) -> Result<usize, Error> {
        let text = std::str::from_utf8(program)
            .map_err(|error| decode(format!("input is not UTF-8: {error}")))?;
        let tokens = self.tokens(text)?;
        // A suffix such as "read" can also be part of a longer name.
        // Keep the operands together until the lexer confirms a consumer.
        let consumer = tokens.last().is_some_and(|t| {
            t.kind == TokenKind::Operator && READ_OPERATORS.contains(&t.value.as_slice())
        });
        if self.depth != 0 || !consumer {
            self.pending = tokens;
            return Ok(0);
        }
        self.inline_length(&tokens, data)
    }

    fn inline_length(&self, tokens: &[Token], data: &[u8]) -> Result<usize, Error> {
        let Some(file) = tokens.iter().rposition(|t| operator(t, b"currentfile")) else {
            return Ok(0);
        };
        let mut operands = &tokens[file + 1..];
        let mut outer_filter = None;
        while let [name, filter, rest @ ..] = operands {
            if name.kind != TokenKind::Name || !operator(filter, b"filter") {
                break;
            }
            // The first filter in a chain reads the original file.
            outer_filter.get_or_insert(name.value.as_slice());
            operands = rest;
        }
        // An image takes either a file directly or a procedure that reads
        // chunks from it. The operands on either side describe the same image.
        let (args, tail, reader) = if file > 0 && tokens[file - 1].kind == TokenKind::ProcOpen {
            let Some(close) = operands.iter().position(|t| t.kind == TokenKind::ProcClose) else {
                return Ok(0);
            };
            let [body @ .., pop] = &operands[..close] else {
                return Ok(0);
            };
            if !operator(pop, b"pop") {
                return Ok(0);
            }
            (&tokens[..file - 1], &operands[close + 1..], Some(body))
        } else if operands.last().is_some_and(is_image) {
            (&tokens[..file], operands, None)
        } else {
            return self.file_read(operands, outer_filter, None, data);
        };
        let image = match tail {
            [op] if operator(op, b"image") || operator(op, b"imagemask") => {
                self.positional_image(args, operator(op, b"imagemask"), 1)
            }
            [multi, count, op] if operator(multi, b"false") && operator(op, b"colorimage") => self
                .size(count)
                .and_then(|n| self.positional_image(args, false, n)),
            [fields @ .., end, op] if end.kind == TokenKind::DictClose && is_image(op) => {
                let Some((key, before)) = args.split_last() else {
                    return Ok(0);
                };
                if key.kind != TokenKind::Name || key.value != b"DataSource" {
                    return Ok(0);
                }
                self.dictionary_image(before, fields, operator(op, b"imagemask"))
            }
            _ => return Ok(0),
        };
        if let Some(body) = reader {
            return self.file_read(body, outer_filter, image, data);
        }
        match (outer_filter, image) {
            (Some(name), _) => filtered_length(name, data),
            (None, Some(image)) => binary_length(1, Some(image), data),
            (None, None) => Ok(0),
        }
    }

    fn file_read(
        &self,
        operands: &[Token],
        filter: Option<&[u8]>,
        image: Option<Image>,
        data: &[u8],
    ) -> Result<usize, Error> {
        let Some((op, args)) = operands.split_last() else {
            return Ok(0);
        };
        if operator(op, b"read") && args.is_empty() && image.is_none() {
            return filter.map_or(Ok(data.len().min(1)), |name| filtered_length(name, data));
        }
        let line = operator(op, b"readline");
        if !line && !operator(op, b"readstring") {
            return Ok(0);
        }
        let Some(chunk) = self.buffer_length(args)? else {
            return Ok(0);
        };
        match filter {
            Some(name) => filtered_length(name, data),
            None if line => line_length(chunk, data),
            None => binary_length(chunk, image, data),
        }
    }

    fn buffer_length(&self, args: &[Token]) -> Result<Option<usize>, Error> {
        match args {
            [count, string] if operator(string, b"string") => {
                let size = self.size(count);
                if size.is_none() && count.kind == TokenKind::Number {
                    return Err(decode("invalid currentfile read size"));
                }
                Ok(size)
            }
            [name] => match self.value(name) {
                Some(Binding::Buffer(length)) => Ok(Some(length)),
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }

    fn positional_image(&self, args: &[Token], mask: bool, components: usize) -> Option<Image> {
        let (matrix, preceding) = args.split_last()?;
        let dimensions = if matrix.kind == TokenKind::ArrayClose {
            let open = preceding
                .iter()
                .rposition(|t| t.kind == TokenKind::ArrayOpen)?;
            &preceding[..open]
        } else {
            preceding
        };
        let [.., width, height, bits] = dimensions else {
            return None;
        };
        Some(Image {
            width: self.size(width)?,
            height: self.size(height)?,
            bits: if mask { 1 } else { self.size(bits)? },
            components,
        })
    }

    fn dictionary_image(&self, before: &[Token], fields: &[Token], mask: bool) -> Option<Image> {
        let start = before.iter().rposition(|t| t.kind == TokenKind::DictOpen)?;
        // Dictionary keys can occur on either side of the source procedure.
        let field = |name: &[u8]| {
            before[start + 1..]
                .windows(2)
                .chain(fields.windows(2))
                .find(|pair| pair[0].kind == TokenKind::Name && pair[0].value == name)
                .and_then(|pair| self.size(&pair[1]))
        };
        Some(Image {
            width: field(b"Width")?,
            height: field(b"Height")?,
            bits: if mask { 1 } else { field(b"BitsPerComponent")? },
            components: 1,
        })
    }
}

const READ_OPERATORS: &[&[u8]] = &[
    b"read",
    b"readline",
    b"readstring",
    b"image",
    b"imagemask",
    b"colorimage",
];

// Stop before possible inline bytes. The lexer must confirm the operator
// and its operands before we consume anything from the file.
pub(super) fn may_read(program: &[u8]) -> bool {
    READ_OPERATORS.iter().any(|op| program.ends_with(op))
}

fn operator(token: &Token, name: &[u8]) -> bool {
    token.kind == TokenKind::Operator && token.value == name
}

fn is_image(token: &Token) -> bool {
    operator(token, b"image") || operator(token, b"imagemask") || operator(token, b"colorimage")
}

struct Image {
    width: usize,
    height: usize,
    bits: usize,
    components: usize,
}

fn line_length(capacity: usize, data: &[u8]) -> Result<usize, Error> {
    let end = data
        .iter()
        .position(|byte| matches!(byte, b'\r' | b'\n'))
        .unwrap_or(data.len());
    if end > capacity {
        return Err(decode("currentfile line exceeds buffer length"));
    }
    // The line ending is consumed but does not occupy space in the string.
    let terminator = match &data[end..] {
        [] => 0,
        [b'\r', b'\n', ..] => 2,
        _ => 1,
    };
    Ok(end + terminator)
}

fn binary_length(chunk: usize, image: Option<Image>, data: &[u8]) -> Result<usize, Error> {
    let length = if let Some(image) = image {
        if chunk == 0 {
            return Err(decode("empty currentfile image buffer"));
        }
        // Each row starts on a byte boundary. The image invokes its source
        // until it has enough samples, consuming a full buffer on every call.
        image
            .width
            .checked_mul(image.bits)
            .and_then(|bits| bits.checked_mul(image.components))
            .and_then(|row_bits| row_bits.div_ceil(8).checked_mul(image.height))
            .and_then(|bytes| bytes.div_ceil(chunk).checked_mul(chunk))
            .ok_or_else(|| decode("currentfile image size overflow"))?
    } else {
        chunk
    };
    if length > data.len() {
        return Err(decode("truncated currentfile string"));
    }
    Ok(length)
}

fn filtered_length(name: &[u8], data: &[u8]) -> Result<usize, Error> {
    let end = match name {
        b"ASCII85Decode" => b"~>".as_slice(),
        b"ASCIIHexDecode" => b">",
        _ => return Ok(0),
    };
    data.windows(end.len())
        .position(|window| window == end)
        .map(|offset| offset + end.len())
        .ok_or_else(|| decode("unterminated currentfile filter data"))
}
