//! The currencies money is counted in: ISO 4217, list one, as its maintenance agency SIX published it on 2026-09-17.
//! Codes without a number of minor digits (gold, drawing rights, the test code) are not there: money has a scale.

/// An ISO 4217 code of the table, with its digits after the point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Currency {
    code: &'static str,
    digits: u32,
}

/// Minor digits, and the codes that have them.
const TABLE: [(u32, &str); 4] = [
    (0, "BIF CLP DJF GNF ISK JPY KMF KRW PYG RWF UGX UYI VND VUV XAF XOF XPF"),
    (
        2,
        "AED AFN ALL AMD AOA ARS AUD AWG AZN BAM BBD BDT BMD BND BOB BOV BRL BSD BTN BWP BYN BZD CAD CDF CHE CHF CHW \
         CNY COP COU CRC CUP CVE CZK DKK DOP DZD EGP ERN ETB EUR FJD FKP GBP GEL GHS GIP GMD GTQ GYD HKD HNL HTG HUF \
         IDR ILS INR IRR JMD KES KGS KHR KPW KYD KZT LAK LBP LKR LRD LSL MAD MDL MGA MKD MMK MNT MOP MRU MUR MVR MWK \
         MXN MXV MYR MZN NAD NGN NIO NOK NPR NZD PAB PEN PGK PHP PKR PLN QAR RON RSD RUB SAR SBD SCR SDG SEK SGD SHP \
         SLE SOS SRD SSP STN SVC SYP SZL THB TJS TMT TOP TRY TTD TWD TZS UAH USD USN UYU UZS VED VES WST XAD XCD XCG \
         YER ZAR ZMW ZWG",
    ),
    (3, "BHD IQD JOD KWD LYD OMR TND"),
    (4, "CLF UYW"),
];

impl Currency {
    pub fn named(code: &str) -> Option<Currency> {
        Currency::all().find(|c| c.code == code)
    }

    pub fn all() -> impl Iterator<Item = Currency> {
        TABLE.iter().flat_map(|(digits, codes)| codes.split(' ').map(|code| Currency { code, digits: *digits }))
    }

    pub fn code(self) -> &'static str {
        self.code
    }

    /// Digits after the point: 2 for `USD`, 0 for `JPY`.
    pub fn digits(self) -> u32 {
        self.digits
    }
}
