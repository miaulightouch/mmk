//! The contract between MMK and its decoder (mmk-core), generated from `proto/mmk.proto`: see that file for
//! what each message means and how versions work.

/// Messages of the contract (`mmk.v1`).
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/mmk.v1.rs"));
}

pub use prost::Message;

/// Contract version. A decoder is loaded only when its major version is this one; a minor version only adds.
pub const CONTRACT_MAJOR: u32 = 1;
pub const CONTRACT_MINOR: u32 = 0;

#[cfg(test)]
mod tests {
    use super::v1::*;
    use super::*;

    #[test]
    fn round_trip() {
        let e = Event { kind: Some(event::Kind::Hit(Hit { seq: 7, t: 1.5, src: 1, dst: 2, skill: 3, amount: 1234, absorbed: 0, flags: 1, estimated: false })) };
        let b = e.encode_to_vec();
        assert_eq!(Event::decode(&b[..]).unwrap(), e);
    }

    /// An older reader skips what a newer writer added: a field number it does not know is ignored.
    #[test]
    fn unknown_fields_are_skipped() {
        let mut b = Hit { seq: 9, amount: 5, ..Default::default() }.encode_to_vec();
        // Field 100, varint 42: what a later minor version might add.
        prost::encoding::uint64::encode(100, &42, &mut b);
        let h = Hit::decode(&b[..]).unwrap();
        assert_eq!((h.seq, h.amount), (9, 5));
    }

    /// An oneof case a reader does not know decodes as no case, not as an error.
    #[test]
    fn unknown_event_kind_is_none() {
        let mut b = vec![];
        prost::encoding::message::encode(99, &Ack {}, &mut b);
        assert_eq!(Event::decode(&b[..]).unwrap().kind, None);
    }
}
