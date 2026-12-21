//! SHA-256 against published answers, however the bytes arrive.

use spec_lang_wire::{Sha256, sha256};

fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

fn of_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.bytes(bytes);
    hex(h.finish())
}

/// The examples NIST publishes for FIPS 180-4, and its long message.
#[test]
fn the_published_vectors() {
    let vectors: [(&[u8], &str); 5] = [
        (b"", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
        (b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
        (
            b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
        ),
        (&[b'a'; 1_000_000], "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"),
    ];
    for (message, want) in vectors {
        assert_eq!(of_bytes(message), want, "{} bytes", message.len());
    }
}

/// Every length around the block and the padding, cut in two at every place.
#[test]
fn a_hash_does_not_depend_on_how_the_bytes_arrive() {
    let message: Vec<u8> = (0..=255).cycle().take(130).collect();
    for len in 0..message.len() {
        let whole = of_bytes(&message[..len]);
        for cut in 0..=len {
            let mut h = Sha256::new();
            h.bytes(&message[..cut]);
            h.bytes(&message[cut..len]);
            assert_eq!(hex(h.finish()), whole, "{len} bytes cut at {cut}");
        }
    }
}

#[test]
fn lists_that_read_the_same_hash_apart() {
    let lists: [&[&[u8]]; 6] = [&[], &[b""], &[b"", b""], &[b"abc"], &[b"ab", b"c"], &[b"a", b"bc"]];
    let mut hashes: Vec<_> = lists.iter().map(|l| sha256(l)).collect();
    hashes.sort_unstable();
    hashes.dedup();
    assert_eq!(hashes.len(), lists.len());
    // The length is eight bytes, the highest first: another tool can compute the same hash.
    assert_eq!(hex(sha256(&[b"ab"])), of_bytes(b"\0\0\0\0\0\0\0\x02ab"));
}
