use serde_json::{json, Map, Value};
use stellar_baselib::xdr::{
    AccountId, Duration, Int128Parts, PublicKey, ScAddress, ScVal, TimePoint, UInt128Parts,
};

/// Convert a Soroban [`ScVal`] into a human-readable [`serde_json::Value`].
///
/// - Addresses are rendered as Stellar strkeys (`G…` or `C…`).
/// - `i128` and `u128` (and `i256`/`u256`) are rendered as decimal strings to avoid
///   IEEE-754 precision loss in JSON consumers.
/// - `Bytes` are rendered as lowercase hex strings.
/// - `Vec` and `Map` are converted recursively.
pub fn scval_to_json(val: &ScVal) -> Value {
    match val {
        ScVal::Bool(b) => Value::Bool(*b),
        ScVal::Void => Value::Null,
        ScVal::U32(n) => json!(n),
        ScVal::I32(n) => json!(n),
        ScVal::U64(n) => json!(n),
        ScVal::I64(n) => json!(n),
        ScVal::Timepoint(TimePoint(t)) => json!(t),
        ScVal::Duration(Duration(d)) => json!(d),
        ScVal::U128(UInt128Parts { hi, lo }) => {
            let v: u128 = ((*hi as u128) << 64) | (*lo as u128);
            Value::String(v.to_string())
        }
        ScVal::I128(Int128Parts { hi, lo }) => {
            let v: i128 = ((*hi as i128) << 64) | (*lo as i128);
            Value::String(v.to_string())
        }
        ScVal::U256(parts) => Value::String(format!(
            "0x{:016x}{:016x}{:016x}{:016x}",
            parts.hi_hi, parts.hi_lo, parts.lo_hi, parts.lo_lo
        )),
        ScVal::I256(parts) => Value::String(format!(
            "0x{:016x}{:016x}{:016x}{:016x}",
            parts.hi_hi, parts.hi_lo, parts.lo_hi, parts.lo_lo
        )),
        ScVal::Bytes(b) => Value::String(hex::encode(b.as_slice())),
        ScVal::String(s) => Value::String(String::from_utf8_lossy(s.as_slice()).into_owned()),
        ScVal::Symbol(s) => Value::String(String::from_utf8_lossy(s.as_slice()).into_owned()),
        ScVal::Vec(opt) => match opt {
            Some(v) => Value::Array(v.iter().map(scval_to_json).collect()),
            None => Value::Array(Vec::new()),
        },
        ScVal::Map(opt) => {
            let mut out = Map::new();
            if let Some(m) = opt {
                for entry in m.iter() {
                    let key = scval_key_to_string(&entry.key);
                    out.insert(key, scval_to_json(&entry.val));
                }
            }
            Value::Object(out)
        }
        ScVal::Address(addr) => Value::String(sc_address_to_strkey(addr)),
        ScVal::Error(err) => Value::String(format!("{err:?}")),
        ScVal::ContractInstance(inst) => Value::String(format!("{inst:?}")),
        ScVal::LedgerKeyContractInstance => Value::String("LedgerKeyContractInstance".to_string()),
        ScVal::LedgerKeyNonce(nonce) => json!({ "nonce": nonce.nonce }),
    }
}

fn scval_key_to_string(key: &ScVal) -> String {
    match key {
        ScVal::Symbol(s) => String::from_utf8_lossy(s.as_slice()).into_owned(),
        ScVal::String(s) => String::from_utf8_lossy(s.as_slice()).into_owned(),
        ScVal::Address(a) => sc_address_to_strkey(a),
        other => match scval_to_json(other) {
            Value::String(s) => s,
            v => v.to_string(),
        },
    }
}

fn sc_address_to_strkey(addr: &ScAddress) -> String {
    match addr {
        ScAddress::Account(AccountId(PublicKey::PublicKeyTypeEd25519(k))) => {
            stellar_strkey::ed25519::PublicKey(k.0).to_string()
        }
        ScAddress::Contract(c) => stellar_strkey::Contract(c.0 .0).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellar_baselib::xdr::{
        Hash, ScBytes, ScMap, ScMapEntry, ScString, ScSymbol, ScVec, Uint256,
    };

    #[test]
    fn primitives_decode_correctly() {
        assert_eq!(scval_to_json(&ScVal::Bool(true)), json!(true));
        assert_eq!(scval_to_json(&ScVal::Bool(false)), json!(false));
        assert_eq!(scval_to_json(&ScVal::Void), Value::Null);
        assert_eq!(scval_to_json(&ScVal::U32(42)), json!(42));
        assert_eq!(scval_to_json(&ScVal::I32(-7)), json!(-7));
        assert_eq!(scval_to_json(&ScVal::U64(999_999)), json!(999_999));
        assert_eq!(scval_to_json(&ScVal::I64(-123_456)), json!(-123_456));
    }

    #[test]
    fn i128_and_u128_decode_as_strings() {
        let neg: i128 = -123_456_789_012_345_678_901_234_567_890;
        let val = ScVal::I128(Int128Parts {
            hi: (neg >> 64) as i64,
            lo: neg as u64,
        });
        assert_eq!(scval_to_json(&val), json!(neg.to_string()));

        let pos: u128 = 340_282_366_920_938_463_463_374_607_431_768_211_455;
        let uval = ScVal::U128(UInt128Parts {
            hi: (pos >> 64) as u64,
            lo: pos as u64,
        });
        assert_eq!(scval_to_json(&uval), json!(pos.to_string()));
    }

    #[test]
    fn bytes_string_and_symbol_decode() {
        let b = ScVal::Bytes(ScBytes::try_from(vec![0xde, 0xad, 0xbe, 0xef]).unwrap());
        assert_eq!(scval_to_json(&b), json!("deadbeef"));

        let s = ScVal::String(ScString::try_from("hello".as_bytes().to_vec()).unwrap());
        assert_eq!(scval_to_json(&s), json!("hello"));

        let sym = ScVal::Symbol(ScSymbol::try_from("fee_bps".as_bytes().to_vec()).unwrap());
        assert_eq!(scval_to_json(&sym), json!("fee_bps"));
    }

    #[test]
    fn addresses_decode_as_strkeys() {
        let g = ScVal::Address(ScAddress::Account(AccountId(
            PublicKey::PublicKeyTypeEd25519(Uint256([0u8; 32])),
        )));
        assert_eq!(
            scval_to_json(&g),
            json!("GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF")
        );

        let c = ScVal::Address(ScAddress::Contract(stellar_baselib::xdr::ContractId(Hash(
            [0u8; 32],
        ))));
        assert_eq!(
            scval_to_json(&c),
            json!("CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABSC4")
        );
    }

    #[test]
    fn vec_and_map_decode_recursively() {
        let vec_val = ScVal::Vec(Some(
            ScVec::try_from(vec![ScVal::U32(1), ScVal::Bool(true)]).unwrap(),
        ));
        assert_eq!(scval_to_json(&vec_val), json!([1, true]));
        assert_eq!(scval_to_json(&ScVal::Vec(None)), json!([]));

        let map_val = ScVal::Map(Some(
            ScMap::try_from(vec![
                ScMapEntry {
                    key: ScVal::Symbol(ScSymbol::try_from(b"bps".to_vec()).unwrap()),
                    val: ScVal::U32(500),
                },
                ScMapEntry {
                    key: ScVal::Symbol(ScSymbol::try_from(b"paused".to_vec()).unwrap()),
                    val: ScVal::Bool(false),
                },
            ])
            .unwrap(),
        ));
        assert_eq!(scval_to_json(&map_val), json!({ "bps": 500, "paused": false }));
        assert_eq!(scval_to_json(&ScVal::Map(None)), json!({}));
    }
}
