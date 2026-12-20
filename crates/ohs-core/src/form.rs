//! Form bodies as browsers send them (`application/x-www-form-urlencoded`).

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormError {
    /// A `%` not followed by two hex digits.
    BadEscape,
    /// The decoded bytes are not UTF-8.
    NotUtf8,
}

/// The decoded value of the field `name`, or `None` when the body has no such field.
/// `+` is a space and `%XX` is one byte.
pub fn field(body: &str, name: &str) -> Result<Option<String>, FormError> {
    match body
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
    {
        Some((_, value)) => decode(value).map(Some),
        None => Ok(None),
    }
}

fn decode(value: &str) -> Result<String, FormError> {
    let mut bytes = Vec::with_capacity(value.len());
    let mut rest = value.as_bytes();
    while let Some((&b, tail)) = rest.split_first() {
        rest = tail;
        match b {
            b'+' => bytes.push(b' '),
            b'%' => {
                let &[hi, lo, ..] = rest else {
                    return Err(FormError::BadEscape);
                };
                let digit = |b: u8| char::from(b).to_digit(16).ok_or(FormError::BadEscape);
                bytes.push((digit(hi)? * 16 + digit(lo)?) as u8);
                rest = &rest[2..];
            }
            _ => bytes.push(b),
        }
    }
    String::from_utf8(bytes).map_err(|_| FormError::NotUtf8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_plus_and_escapes_decode() {
        assert_eq!(
            field("name=Robin+B&text=caf%C3%A9", "text"),
            Ok(Some("café".into()))
        );
        assert_eq!(field("name=Robin+B", "name"), Ok(Some("Robin B".into())));
    }

    #[test]
    fn form_bad_input_is_an_error() {
        assert_eq!(field("text=%E", "text"), Err(FormError::BadEscape));
        assert_eq!(field("text=%zz", "text"), Err(FormError::BadEscape));
        assert_eq!(field("text=%+1", "text"), Err(FormError::BadEscape));
        assert_eq!(field("text=%FF", "text"), Err(FormError::NotUtf8));
        assert_eq!(field("name=Robin", "text"), Ok(None));
    }
}
