//! Input checks for the PostScript page model. Only the format lexer
//! decides which bytes are operators, procedure delimiters or literals.

use super::{Error, Format};
use eikogram_postscript::{tokenize, Token, TokenKind};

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
}

impl Input {
    fn tokens(&mut self, text: &str) -> Result<Vec<Token>, Error> {
        let tokens = tokenize(text).map_err(decode)?;
        for token in &tokens {
            match token.kind {
                TokenKind::ProcOpen => self.depth += 1,
                TokenKind::ProcClose => {
                    self.depth = self
                        .depth
                        .checked_sub(1)
                        .ok_or_else(|| decode("unmatched '}' in PostScript program"))?;
                }
                _ => {}
            }
        }
        Ok(tokens)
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
        self.pending.extend(tokens);
        if self.depth != 0 {
            return Ok(0);
        }
        let tokens = std::mem::take(&mut self.pending);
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
        let mut image_args = None;
        if let [body @ .., pop, close, image] = operands {
            if file > 0
                && tokens[file - 1].kind == TokenKind::ProcOpen
                && operator(pop, b"pop")
                && close.kind == TokenKind::ProcClose
                && operator(image, b"image")
            {
                image_args = Some(&tokens[..file - 1]);
                operands = body;
            }
        }
        match operands {
            [count, string, read]
                if operator(string, b"string") && operator(read, b"readstring") =>
            {
                match outer_filter {
                    Some(name) => filtered_length(name, data),
                    None => binary_length(count, image_args, data),
                }
            }
            [image]
            | [Token {
                kind: TokenKind::DictClose,
                ..
            }, image]
                if operator(image, b"image")
                    || operator(image, b"imagemask")
                    || operator(image, b"colorimage") =>
            {
                outer_filter.map_or(Ok(0), |name| filtered_length(name, data))
            }
            _ => Ok(0),
        }
    }
}

// Stop before possible inline bytes. The lexer must confirm the operator
// and its operands before we consume anything from the file.
pub(super) fn may_read(program: &[u8]) -> bool {
    program.ends_with(b"readstring")
        || program.ends_with(b"image")
        || program.ends_with(b"imagemask")
}

fn operator(token: &Token, name: &[u8]) -> bool {
    token.kind == TokenKind::Operator && token.value == name
}

fn size(token: &Token) -> Result<usize, Error> {
    std::str::from_utf8(&token.value)
        .ok()
        .and_then(|number| number.parse::<usize>().ok())
        .ok_or_else(|| decode("invalid currentfile read size"))
}

// The positional image operands are width, height, bits per sample,
// image matrix and source procedure. Only literal dimensions are knowable.
fn image_dimensions(args: &[Token]) -> Option<[&Token; 3]> {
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
    let values = [width, height, bits];
    values
        .iter()
        .all(|t| t.kind == TokenKind::Number)
        .then_some(values)
}

fn binary_length(count: &Token, image_args: Option<&[Token]>, data: &[u8]) -> Result<usize, Error> {
    if count.kind != TokenKind::Number {
        return Ok(0);
    }
    let chunk = size(count)?;
    let length = if let Some([width, height, bits]) = image_args.and_then(image_dimensions) {
        if chunk == 0 {
            return Err(decode("empty currentfile image buffer"));
        }
        // Each row starts on a byte boundary. The image invokes its source
        // until it has enough samples, consuming a full buffer on every call.
        let height = size(height)?;
        size(width)?
            .checked_mul(size(bits)?)
            .and_then(|row_bits| row_bits.div_ceil(8).checked_mul(height))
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
