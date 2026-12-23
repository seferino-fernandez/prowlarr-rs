//! CSV written field by field, never held as a whole table.

use std::io::{self, Write};

/// Writes one record and its line end.
pub(super) fn write_row<I>(out: &mut impl Write, fields: I) -> io::Result<()>
where
    I: IntoIterator,
    I::Item: AsRef<str>,
{
    for (index, field) in fields.into_iter().enumerate() {
        if index != 0 {
            out.write_all(b",")?;
        }
        write_field(out, field.as_ref())?;
    }
    writeln!(out)
}

fn write_field(out: &mut impl Write, field: &str) -> io::Result<()> {
    if !field.contains([',', '"', '\n', '\r']) {
        return out.write_all(field.as_bytes());
    }
    out.write_all(b"\"")?;
    for (index, part) in field.split('"').enumerate() {
        if index != 0 {
            out.write_all(b"\"\"")?;
        }
        out.write_all(part.as_bytes())?;
    }
    out.write_all(b"\"")
}
