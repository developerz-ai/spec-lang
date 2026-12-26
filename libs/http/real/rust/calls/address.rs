//! Whether everybody reaches an address, and a host as it is written. The tables are those of `libs/http/contract.slg`.

use std::net::IpAddr;

/// What is special of IPv4.
const KEPT_4: [&str; 18] = [
    "0.0.0.0/8",
    "10.0.0.0/8",
    "100.64.0.0/10",
    "127.0.0.0/8",
    "169.254.0.0/16",
    "172.16.0.0/12",
    "192.0.0.0/24",
    "192.0.2.0/24",
    "192.31.196.0/24",
    "192.52.193.0/24",
    "192.88.99.0/24",
    "192.168.0.0/16",
    "192.175.48.0/24",
    "198.18.0.0/15",
    "198.51.100.0/24",
    "203.0.113.0/24",
    "224.0.0.0/4",
    "240.0.0.0/4",
];

/// What IANA has given out of IPv6, and what is special of it.
const GIVEN_6: [&str; 21] = [
    "2001:200::/23",
    "2001:400::/22",
    "2001:800::/21",
    "2001:1200::/23",
    "2001:1400::/22",
    "2001:1800::/21",
    "2001:2000::/19",
    "2001:4000::/21",
    "2001:4800::/22",
    "2001:4c00::/23",
    "2001:5000::/20",
    "2001:8000::/18",
    "2003::/18",
    "2400::/11",
    "2600::/12",
    "2610::/23",
    "2620::/23",
    "2630::/12",
    "2800::/12",
    "2a00::/11",
    "2c00::/12",
];
const KEPT_6: [&str; 2] = ["2001:db8::/32", "2620:4f:8000::/48"];

/// The names that nobody can register, and what networks and their resolvers call themselves.
const KEPT_NAMES: [&str; 17] = [
    "alt",
    "arpa",
    "invalid",
    "local",
    "localhost",
    "onion",
    "test",
    "internal",
    "corp",
    "home",
    "mail",
    "intranet",
    "lan",
    "private",
    "localdomain",
    "svc",
    "consul",
];

/// A host without the brackets that one of IPv6 has.
pub fn bare(host: &str) -> &str {
    host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host)
}

/// `is_public` of the contract, of a host as a `Url` writes it: in small letters, an address in one way, and no `xn--`.
pub fn is_public_host(host: &str) -> bool {
    if let Ok(address) = bare(host).parse() {
        return is_public(address);
    }
    let is_label = |label: &str| {
        let is_sign = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        let is_long = !(1..=63).contains(&label.len());
        !is_long && label.bytes().all(is_sign) && !label.starts_with('-') && !label.ends_with('-')
    };
    let Some((_, last)) = host.rsplit_once('.') else { return false };
    let is_last = last.len() >= 2 && last.bytes().all(|b| b.is_ascii_lowercase()) && !KEPT_NAMES.contains(&last);
    is_last && host.len() <= 253 && host.split('.').all(is_label)
}

pub fn is_public(address: IpAddr) -> bool {
    let is_in = |nets: &[&str]| nets.iter().any(|net| holds(net, address));
    match address {
        IpAddr::V4(_) => !is_in(&KEPT_4),
        IpAddr::V6(_) => is_in(&GIVEN_6) && !is_in(&KEPT_6),
    }
}

/// Whether a network, `10.0.0.0/8`, holds the address: its first bits are the same.
fn holds(net: &str, address: IpAddr) -> bool {
    let Some((first, bits)) = net.split_once('/') else { return false };
    let (Ok(first), Ok(bits)) = (first.parse::<IpAddr>(), bits.parse::<u32>()) else { return false };
    match (first, address) {
        (IpAddr::V4(a), IpAddr::V4(b)) => (a.to_bits() ^ b.to_bits()).leading_zeros() >= bits,
        (IpAddr::V6(a), IpAddr::V6(b)) => (a.to_bits() ^ b.to_bits()).leading_zeros() >= bits,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::is_public;

    #[test]
    fn only_what_everybody_reaches_is_public() {
        let is = |address: &str| is_public(address.parse().unwrap());
        for address in ["8.8.8.8", "172.15.0.1", "172.32.0.1", "100.128.0.1", "2606:4700::1111", "2001:4860:4860::8888"]
        {
            assert!(is(address), "{address}");
        }
        for address in [
            "127.0.0.1",
            "0.0.0.0",
            "10.0.0.7",
            "172.16.0.1",
            "172.31.255.255",
            "169.254.169.254",
            "255.255.255.255",
            "::",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "::ffff:8.8.8.8",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "2001:db8::1",
            "2620:4f:8000::1",
        ] {
            assert!(!is(address), "{address}");
        }
    }
}
