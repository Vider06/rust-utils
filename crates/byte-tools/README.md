# rsutil-bytes

Bounds-checked binary cursor operations and byte-count formatting/parsing using SI or IEC units.

## Install

~~~toml
[dependencies]
rsutil-bytes = "0.2"
~~~

## Public API

`ByteReader<'a>::new(&[u8])` creates a borrowing cursor. `position()`, `remaining()`, and `is_empty()` inspect it. `peek_bytes(n)` does not advance; `read_bytes(n)` and `read_array::<N>()` advance; `skip(n)` advances without returning data. Typed reads: `read_u8`, `read_i8`, and `read_u16`/`read_i16`/`read_u32`/`read_i32`/`read_u64`/`read_i64`/`read_f32`/`read_f64` with `_le` or `_be` suffixes. Multi-byte reads always specify byte order; floats are IEEE-754.

`ReadError::UnexpectedEof { needed, remaining }` describes insufficient input. `ByteBase::Decimal` uses 1000-based kB/MB/...; `ByteBase::Binary` uses 1024-based KiB/MiB/.... `format_bytes(bytes, base)` returns `String`. `parse_bytes(input, base)` parses the matching unit family into an exact `u64`; unit spelling is case-sensitive, and fractions are accepted only when they resolve to a whole number of bytes. `ParseBytesError` distinguishes malformed input, unknown/mismatched units, fractional bytes, and overflow.

## Usage

~~~rust
use rsutil_bytes::{ByteBase, ByteReader, format_bytes, parse_bytes};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let packet = [0x34, 0x12, 0x00, 0x2a];
    let mut reader = ByteReader::new(&packet);
    assert_eq!(reader.read_u16_le()?, 0x1234);
    assert_eq!(reader.read_u16_be()?, 42);
    assert_eq!(format_bytes(1536, ByteBase::Binary), "1.5 KiB");
    assert_eq!(parse_bytes("64 MiB", ByteBase::Binary)?, 67_108_864);
    Ok(())
}
~~~

## Errors and recovery

| Error | Meaning | Recovery |
| --- | --- | --- |
| `UnexpectedEof { needed, remaining }` | Requested operation needs more bytes. | Validate packet length and cursor position before parsing. |

Failed reads and skip leave the cursor unchanged; peek never advances. Do not silently pad truncated input unless the format explicitly requires it.
